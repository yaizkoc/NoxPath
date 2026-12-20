//! Dosya sistemi işlemleri: listeleme, arama, tür adı. UI iş parçacığını asla bloklamaz.
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Listeleme: dosya adı. Arama: kök klasöre göreli yol.
    pub name: String,
    pub size: u64,
    /// FILETIME (1601'den beri 100ns).
    pub mtime: u64,
    pub dir: bool,
    pub hidden: bool,
}

pub enum Msg {
    /// İlk görünür parça (sırasız), kullanıcı beklemesin diye.
    Preview(Vec<Entry>),
    /// Arama sonucu parçası.
    Batch(Vec<Entry>),
    /// Listelemenin sıralı ve tam hali.
    Final(Vec<Entry>),
    Done,
    Error(String),
}

const HIDDEN_SYSTEM: u32 = 0x2 | 0x4;

fn entry_of(de: &fs::DirEntry, name: String) -> Option<(Entry, bool)> {
    let ft = de.file_type().ok()?;
    let md = de.metadata().ok()?;
    let dir = ft.is_dir();
    let link = ft.is_symlink();
    Some((
        Entry { name, size: if dir { 0 } else { md.file_size() }, mtime: md.last_write_time(), dir, hidden: md.file_attributes() & HIDDEN_SYSTEM != 0 },
        link,
    ))
}

pub fn sort_entries(v: &mut [Entry]) {
    v.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortCol {
    Name,
    Date,
    Kind,
    Size,
}

/// Klasörler her zaman önce gelir.
pub fn sort_by(v: &mut [Entry], col: SortCol, asc: bool) {
    match col {
        SortCol::Name => v.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase())),
        SortCol::Kind => v.sort_by_cached_key(|e| (!e.dir, ext_of(&e.name), e.name.to_lowercase())),
        SortCol::Date => v.sort_by_key(|e| (!e.dir, e.mtime)),
        SortCol::Size => v.sort_by_key(|e| (!e.dir, e.size)),
    }
    if !asc {
        // Ters sırada da klasörler önce kalsın.
        v.reverse();
        let n = v.iter().take_while(|e| !e.dir).count();
        v.rotate_left(n);
    }
}

pub fn ext_of(name: &str) -> String {
    let f = name.rsplit(['\\', '/']).next().unwrap_or(name);
    match f.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => e.to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// Klasörü listeler. `tx` kopunca (sekme yeni yere gitti) veya `cancel` set olunca durur.
pub fn list_dir(path: PathBuf, show_hidden: bool, sort: (SortCol, bool), cancel: Arc<AtomicBool>, tx: Sender<Msg>, wake: impl Fn()) {
    let rd = match fs::read_dir(&path) {
        Ok(r) => r,
        Err(e) => {
            let _ = tx.send(Msg::Error(e.to_string()));
            wake();
            return;
        }
    };
    let mut all: Vec<Entry> = Vec::new();
    let mut previewed = false;
    for de in rd {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let Ok(de) = de else { continue };
        let name = de.file_name().to_string_lossy().into_owned();
        if let Some((e, _)) = entry_of(&de, name)
            && (show_hidden || !e.hidden)
        {
            all.push(e);
        }
        if !previewed && all.len() == 1000 {
            previewed = true;
            if tx.send(Msg::Preview(all.clone())).is_err() {
                return;
            }
            wake();
        }
    }
    // Sıralama bu iş parçacığında yapılır; arayüz iş parçacığı sıralamaya hiç dokunmaz.
    sort_by(&mut all, sort.0, sort.1);
    let _ = tx.send(Msg::Final(all));
    wake();
}

/// Özyinelemeli ad araması (alt dizin dahil). Sembolik bağ/junction izlenmez (döngü önlemi).
pub fn search(root: PathBuf, query: String, show_hidden: bool, cancel: Arc<AtomicBool>, tx: Sender<Msg>, wake: impl Fn()) {
    let q = query.to_lowercase();
    let mut stack = vec![root.clone()];
    let mut batch: Vec<Entry> = Vec::new();
    let mut last = Instant::now();
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for de in rd {
            let Ok(de) = de else { continue };
            let name = de.file_name().to_string_lossy().into_owned();
            let Some((mut e, link)) = entry_of(&de, name) else { continue };
            if e.hidden && !show_hidden {
                continue;
            }
            if e.dir && !link {
                stack.push(de.path());
            }
            if e.name.to_lowercase().contains(&q) {
                let p = de.path();
                e.name = p.strip_prefix(&root).unwrap_or(&p).to_string_lossy().into_owned();
                batch.push(e);
            }
            if batch.len() >= 500 || (!batch.is_empty() && last.elapsed() > Duration::from_millis(60)) {
                if tx.send(Msg::Batch(std::mem::take(&mut batch))).is_err() {
                    return;
                }
                last = Instant::now();
                wake();
            }
        }
    }
    if !batch.is_empty() {
        let _ = tx.send(Msg::Batch(batch));
    }
    let _ = tx.send(Msg::Done);
    wake();
}

pub fn kind_of(e: &Entry) -> String {
    if e.dir {
        return "Klasör".into();
    }
    let file = Path::new(&e.name).file_name().and_then(|s| s.to_str()).unwrap_or("");
    match file.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => format!("{} dosyası", ext.to_uppercase()),
        _ => "Dosya".into(),
    }
}

pub fn fmt_size(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if b < 1024 {
        return format!("{b} B");
    }
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    format!("{v:.1} {}", U[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("fe_test_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn list_sorts_dirs_first_case_insensitive() {
        let d = tmp("list");
        fs::create_dir(d.join("zeta")).unwrap();
        fs::write(d.join("b.txt"), b"hello").unwrap();
        fs::write(d.join("A.txt"), b"").unwrap();
        let (tx, rx) = channel();
        list_dir(d.clone(), true, (SortCol::Name, true), Arc::new(AtomicBool::new(false)), tx, || {});
        let Msg::Final(v) = rx.iter().last().unwrap() else { panic!("Final bekleniyordu") };
        let names: Vec<_> = v.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["zeta", "A.txt", "b.txt"]);
        assert_eq!(v[2].size, 5);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn missing_dir_reports_error() {
        let (tx, rx) = channel();
        list_dir(PathBuf::from("Z:\\yok\\boyle\\klasor"), true, (SortCol::Name, true), Arc::new(AtomicBool::new(false)), tx, || {});
        assert!(matches!(rx.recv().unwrap(), Msg::Error(_)));
    }

    #[test]
    fn search_is_recursive_and_case_insensitive() {
        let d = tmp("search");
        fs::create_dir_all(d.join("a").join("b")).unwrap();
        fs::write(d.join("a").join("b").join("Rapor.PDF"), b"x").unwrap();
        fs::write(d.join("other.txt"), b"x").unwrap();
        let (tx, rx) = channel();
        search(d.clone(), "rapor".into(), true, Arc::new(AtomicBool::new(false)), tx, || {});
        let mut found = vec![];
        for m in rx.iter() {
            match m {
                Msg::Batch(v) => found.extend(v),
                Msg::Done => break,
                _ => {}
            }
        }
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "a\\b\\Rapor.PDF");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn sort_columns_keep_folders_first() {
        let mk = |n: &str, size, dir| Entry { name: n.into(), size, mtime: size, dir, hidden: false };
        let mut v = vec![mk("b.txt", 5, false), mk("d", 0, true), mk("a.rs", 9, false), mk("e", 0, true)];
        sort_by(&mut v, SortCol::Size, true);
        assert_eq!(v.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["d", "e", "b.txt", "a.rs"]);
        sort_by(&mut v, SortCol::Size, false);
        assert_eq!(v.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["e", "d", "a.rs", "b.txt"]);
        sort_by(&mut v, SortCol::Kind, true);
        assert_eq!(v[2].name, "a.rs");
    }

    #[test]
    fn cancel_stops_listing() {
        let d = tmp("cancel");
        fs::write(d.join("x"), b"").unwrap();
        let (tx, rx) = channel();
        list_dir(d.clone(), true, (SortCol::Name, true), Arc::new(AtomicBool::new(true)), tx, || {});
        assert!(rx.try_recv().is_err());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn kind_and_size_text() {
        let f = |n: &str, dir| Entry { name: n.into(), size: 0, mtime: 0, dir, hidden: false };
        assert_eq!(kind_of(&f("x.png", false)), "PNG dosyası");
        assert_eq!(kind_of(&f(".gitignore", false)), "Dosya");
        assert_eq!(kind_of(&f("klasor", true)), "Klasör");
        assert_eq!(fmt_size(1536), "1.5 KB");
        assert_eq!(fmt_size(10), "10 B");
    }
}
