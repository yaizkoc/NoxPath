//! Dosya işlemleri. İlke: hiçbir işlem mevcut bir dosyanın üzerine yazmaz ve hiçbir şeyi silmez.
//! Çakışmada hedef ad otomatik olarak "ad (2).uzantı" biçimine çevrilir.
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Copy,
    Move,
}

pub fn same_volume(a: &Path, b: &Path) -> bool {
    root_of(a) == root_of(b)
}

fn root_of(p: &Path) -> Option<std::ffi::OsString> {
    p.components().find_map(|c| if let Component::Prefix(x) = c { Some(x.as_os_str().to_ascii_lowercase()) } else { None })
}

/// `dir` içinde var olmayan bir ad üretir: "a.txt" -> "a (2).txt".
pub fn unique_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if fs::symlink_metadata(&first).is_err() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (2..)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| fs::symlink_metadata(p).is_err())
        .unwrap()
}

fn copy_file_new(src: &Path, dst: &Path) -> io::Result<()> {
    let mut r = fs::File::open(src)?;
    let mut w = OpenOptions::new().write(true).create_new(true).open(dst)?; // var olanı asla ezmez
    io::copy(&mut r, &mut w)?;
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> io::Result<()> {
    let md = fs::symlink_metadata(src)?;
    if md.file_type().is_symlink() {
        return Ok(()); // bağlantılar/junction'lar kopyalanmaz (döngü ve beklenmedik kapsam önlemi)
    }
    if md.is_dir() {
        fs::create_dir(dst)?;
        for de in fs::read_dir(src)? {
            let de = de?;
            copy_tree(&de.path(), &dst.join(de.file_name()))?;
        }
        Ok(())
    } else {
        copy_file_new(src, dst)
    }
}

/// Tek öğeyi `dst_dir` içine kopyalar/taşır. Dönen yol oluşan hedeftir.
pub fn transfer(kind: Kind, src: &Path, dst_dir: &Path) -> io::Result<PathBuf> {
    let name = src.file_name().ok_or_else(|| io::Error::other("geçersiz kaynak"))?.to_string_lossy().into_owned();
    if src.is_dir() && dst_dir.starts_with(src) {
        return Err(io::Error::other("klasör kendi içine kopyalanamaz/taşınamaz"));
    }
    if kind == Kind::Move {
        if src.parent() == Some(dst_dir) {
            return Ok(src.to_path_buf()); // aynı yere taşıma: işlem yok
        }
        if root_of(src) != root_of(dst_dir) {
            return Err(io::Error::other("farklı sürücüye taşıma desteklenmiyor (silme içerir); kopyalayıp yapıştırın"));
        }
    }
    let dst = unique_name(dst_dir, &name);
    match kind {
        Kind::Copy => copy_tree(src, &dst)?,
        Kind::Move => fs::rename(src, &dst)?,
    }
    Ok(dst)
}

pub fn new_folder(dir: &Path) -> io::Result<PathBuf> {
    for i in 1.. {
        let n = if i == 1 { "Yeni klasör".to_string() } else { format!("Yeni klasör ({i})") };
        let p = dir.join(n);
        match fs::create_dir(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

/// Boş bir metin belgesi oluşturur; aynı adlı dosya varsa üzerine yazmaz, "Yeni Metin Belgesi (2).txt" gibi yeni ad seçer.
pub fn new_text_file(dir: &Path) -> io::Result<PathBuf> {
    for i in 1.. {
        let n = if i == 1 { "Yeni Metin Belgesi.txt".to_string() } else { format!("Yeni Metin Belgesi ({i}).txt") };
        let p = dir.join(n);
        match fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(_) => return Ok(p),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

pub fn valid_name(n: &str) -> bool {
    let t = n.trim();
    !t.is_empty() && t != "." && t != ".." && !t.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) && !t.ends_with('.')
}

/// Yeniden adlandırma; hedef zaten varsa reddeder (yalnızca büyük/küçük harf değişimine izin verir).
pub fn rename(path: &Path, new_name: &str) -> io::Result<PathBuf> {
    let new_name = new_name.trim();
    if !valid_name(new_name) {
        return Err(io::Error::other("geçersiz ad"));
    }
    let dst = path.with_file_name(new_name);
    let same_ci = path.file_name().map(|f| f.to_string_lossy().to_lowercase()) == Some(new_name.to_lowercase());
    if !same_ci && fs::symlink_metadata(&dst).is_ok() {
        return Err(io::Error::other("bu adla bir öğe zaten var"));
    }
    fs::rename(path, &dst)?;
    Ok(dst)
}


// ───────────── Güvenli aktarım motoru ─────────────
use std::hash::Hasher;
use std::io::{Read, Write};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

/// Çakışma ilkesi. `Replace`: mevcut hedef önce Geri Dönüşüm Kutusu'na gönderilir (kurtarılabilir).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Policy {
    KeepBoth,
    Skip,
    Replace,
}

/// İş denetimi: ilerleme sayaçları ile duraklat/iptal bayrakları.
#[derive(Default)]
pub struct Ctl {
    pub cancel: AtomicBool,
    pub paused: AtomicBool,
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub items_done: AtomicUsize,
    pub current: Mutex<String>,
}

#[derive(Default, Debug)]
pub struct Outcome {
    pub created: Vec<PathBuf>,
    pub errs: Vec<String>,
    pub skipped: usize,
    pub cancelled: bool,
    pub verified: usize,
    /// Bu işlemin oluşturduğu yollar: hata/iptalde yalnızca bunlar geri alınır.
    pub made_files: Vec<PathBuf>,
    pub made_dirs: Vec<PathBuf>,
}

fn tree_size(p: &Path) -> u64 {
    let Ok(md) = fs::symlink_metadata(p) else { return 0 };
    if md.file_type().is_symlink() {
        0
    } else if md.is_dir() {
        fs::read_dir(p).map(|r| r.flatten().map(|e| tree_size(&e.path())).sum()).unwrap_or(0)
    } else {
        md.len()
    }
}

pub fn plan_bytes(srcs: &[PathBuf]) -> u64 {
    srcs.iter().map(|s| tree_size(s)).sum()
}

/// Hedefte zaten var olan adlar (aynı klasöre taşıma hariç).
pub fn conflicts(kind: Kind, srcs: &[PathBuf], dst: &Path) -> Vec<String> {
    srcs.iter()
        .filter(|s| !(kind == Kind::Move && s.parent() == Some(dst)))
        .filter_map(|s| s.file_name().map(|n| n.to_string_lossy().into_owned()))
        .filter(|n| fs::symlink_metadata(dst.join(n)).is_ok())
        .collect()
}

fn wait_if_paused(ctl: &Ctl) -> bool {
    while ctl.paused.load(Ordering::Relaxed) {
        if ctl.cancel.load(Ordering::Relaxed) {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    !ctl.cancel.load(Ordering::Relaxed)
}

fn hash_file(p: &Path) -> io::Result<(u64, u64)> {
    let mut f = fs::File::open(p)?;
    let mut h = std::hash::DefaultHasher::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut n = 0u64;
    loop {
        let k = f.read(&mut buf)?;
        if k == 0 {
            break;
        }
        h.write(&buf[..k]);
        n += k as u64;
    }
    Ok((n, h.finish()))
}

/// Dosyayı geçici `.fe-part` adıyla kopyalar, bütünlüğünü doğrular, sonra son adına çevirir.
/// Hata/iptalde yalnızca bu işlemin oluşturduğu geçici dosya silinir; kaynağa dokunulmaz.
fn copy_file_verified(src: &Path, dst: &Path, ctl: &Ctl, out: &mut Outcome) -> io::Result<()> {
    let part = unique_name(dst.parent().unwrap_or(Path::new(".")), &format!("{}.fe-part", dst.file_name().unwrap_or_default().to_string_lossy()));
    let res = (|| -> io::Result<()> {
        let mut r = fs::File::open(src)?;
        let mut w = OpenOptions::new().write(true).create_new(true).open(&part)?;
        let mut h = std::hash::DefaultHasher::new();
        let mut buf = vec![0u8; 1 << 20];
        let mut n = 0u64;
        loop {
            if !wait_if_paused(ctl) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "iptal edildi"));
            }
            let k = r.read(&mut buf)?;
            if k == 0 {
                break;
            }
            h.write(&buf[..k]);
            w.write_all(&buf[..k])?;
            n += k as u64;
            ctl.done.fetch_add(k as u64, Ordering::Relaxed);
        }
        w.flush()?;
        w.sync_all()?;
        drop(w);
        let (n2, h2) = hash_file(&part)?;
        if n2 != n || h2 != h.finish() {
            return Err(io::Error::other("bütünlük doğrulaması başarısız (kopya kaynakla eşleşmiyor)"));
        }
        if fs::symlink_metadata(dst).is_ok() {
            return Err(io::Error::other("hedef bu sırada oluşturuldu; üzerine yazılmadı"));
        }
        if let Ok(m) = fs::metadata(src).and_then(|m| m.modified()) {
            let _ = fs::File::options().write(true).open(&part).and_then(|f| f.set_modified(m));
        }
        fs::rename(&part, dst)?;
        out.verified += 1;
        out.made_files.push(dst.to_path_buf());
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(&part); // yalnızca bu işlemin kendi geçici dosyası
    }
    res
}

/// Bu işlemin eklediği yolları geri alır: tek tek oluşturulan dosyalar, sonra boşalan klasörler.
/// Özyinelemeli silme yoktur; başkasına ait hiçbir şeye dokunulmaz.
fn rollback(out: &mut Outcome, files_from: usize, dirs_from: usize) {
    for f in out.made_files.drain(files_from..) {
        let _ = fs::remove_file(f);
    }
    for d in out.made_dirs.drain(dirs_from..).rev() {
        let _ = fs::remove_dir(d); // boş değilse başarısız olur, bu istenen davranıştır
    }
}

fn copy_tree_verified(src: &Path, dst: &Path, ctl: &Ctl, out: &mut Outcome) -> io::Result<()> {
    let md = fs::symlink_metadata(src)?;
    if md.file_type().is_symlink() {
        return Ok(());
    }
    if md.is_dir() {
        fs::create_dir(dst)?;
        out.made_dirs.push(dst.to_path_buf());
        for de in fs::read_dir(src)? {
            let de = de?;
            copy_tree_verified(&de.path(), &dst.join(de.file_name()), ctl, out)?;
        }
        Ok(())
    } else {
        *ctl.current.lock().unwrap() = src.file_name().unwrap_or_default().to_string_lossy().into_owned();
        copy_file_verified(src, dst, ctl, out)
    }
}

/// Kopyalama/taşıma işi. Hiçbir koşulda kalıcı silme yapmaz:
/// farklı sürücüye taşımada kaynak, kopya doğrulandıktan sonra yalnızca Geri Dönüşüm Kutusu'na gönderilir.
pub fn run(kind: Kind, srcs: &[PathBuf], dst_dir: &Path, policy: Policy, ctl: &Ctl, recycle: &dyn Fn(&[PathBuf]) -> Result<(), String>) -> Outcome {
    run_with_free(kind, srcs, dst_dir, policy, ctl, recycle, crate::winapi::free_bytes(dst_dir))
}

/// `free`: hedefteki boş bayt (None = bilinmiyor, kontrol atlanır). Yetersizse hiçbir şey kopyalanmaz.
pub fn run_with_free(kind: Kind, srcs: &[PathBuf], dst_dir: &Path, policy: Policy, ctl: &Ctl, recycle: &dyn Fn(&[PathBuf]) -> Result<(), String>, free: Option<u64>) -> Outcome {
    let mut out = Outcome::default();
    ctl.total.store(plan_bytes(srcs), Ordering::Relaxed);
    let need: u64 = srcs.iter().filter(|s| kind == Kind::Copy || !same_volume(s, dst_dir)).map(|s| tree_size(s)).sum();
    if let Some(f) = free
        && need > f
    {
        out.errs.push(format!("Yetersiz disk alanı: {} gerekli, {} boş. Hiçbir şey kopyalanmadı; kaynak korundu.", crate::fsx::fmt_size(need), crate::fsx::fmt_size(f)));
        return out;
    }
    for s in srcs {
        if ctl.cancel.load(Ordering::Relaxed) {
            out.cancelled = true;
            break;
        }
        let Some(name) = s.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        let label = name.clone();
        *ctl.current.lock().unwrap() = label.clone();
        let size = tree_size(s);
        if s.is_dir() && dst_dir.starts_with(s) {
            out.errs.push(format!("{name}: klasör kendi içine kopyalanamaz/taşınamaz"));
            ctl.done.fetch_add(size, Ordering::Relaxed);
            continue;
        }
        if kind == Kind::Move && s.parent() == Some(dst_dir) {
            ctl.items_done.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let exists = fs::symlink_metadata(dst_dir.join(&name)).is_ok();
        let target = if exists {
            match policy {
                Policy::Skip => {
                    out.skipped += 1;
                    ctl.done.fetch_add(size, Ordering::Relaxed);
                    ctl.items_done.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                Policy::KeepBoth => unique_name(dst_dir, &name),
                Policy::Replace => {
                    if let Err(e) = recycle(&[dst_dir.join(&name)]) {
                        out.errs.push(format!("{name}: mevcut öğe Geri Dönüşüm Kutusu'na gönderilemedi ({e}); değiştirilmedi"));
                        ctl.done.fetch_add(size, Ordering::Relaxed);
                        continue;
                    }
                    dst_dir.join(&name)
                }
            }
        } else {
            dst_dir.join(&name)
        };
        let same_vol = same_volume(s, dst_dir);
        let (mf, md) = (out.made_files.len(), out.made_dirs.len());
        let res: io::Result<()> = if kind == Kind::Move && same_vol {
            fs::rename(s, &target).inspect(|_| {
                ctl.done.fetch_add(size, Ordering::Relaxed);
            })
        } else {
            let r = copy_tree_verified(s, &target, ctl, &mut out);
            if r.is_err() {
                rollback(&mut out, mf, md); // yalnızca bu işlemin oluşturduğu dosya/klasörler
            }
            r
        };
        match res {
            Ok(()) => {
                out.made_files.truncate(mf);
                out.made_dirs.truncate(md);
                out.created.push(target.clone());
                if kind == Kind::Move
                    && !same_vol
                    && let Err(e) = recycle(std::slice::from_ref(s))
                {
                    out.errs.push(format!("{name}: kopya doğrulandı ama kaynak Geri Dönüşüm Kutusu'na gönderilemedi ({e}); kaynak korundu"));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                out.cancelled = true;
                break;
            }
            Err(e) => out.errs.push(format!("{name}: {e}")),
        }
        ctl.items_done.fetch_add(1, Ordering::Relaxed);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(n: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("fe_ops_{n}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn copy_never_overwrites() {
        let d = tmp("copy");
        fs::create_dir(d.join("dst")).unwrap();
        fs::write(d.join("a.txt"), b"yeni").unwrap();
        fs::write(d.join("dst").join("a.txt"), b"eski").unwrap();
        let out = transfer(Kind::Copy, &d.join("a.txt"), &d.join("dst")).unwrap();
        assert_eq!(out.file_name().unwrap(), "a (2).txt");
        assert_eq!(fs::read(d.join("dst").join("a.txt")).unwrap(), b"eski");
        assert_eq!(fs::read(&out).unwrap(), b"yeni");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn move_keeps_source_gone_and_never_overwrites() {
        let d = tmp("move");
        fs::create_dir(d.join("dst")).unwrap();
        fs::write(d.join("b.txt"), b"1").unwrap();
        fs::write(d.join("dst").join("b.txt"), b"2").unwrap();
        let out = transfer(Kind::Move, &d.join("b.txt"), &d.join("dst")).unwrap();
        assert!(!d.join("b.txt").exists());
        assert_eq!(fs::read(d.join("dst").join("b.txt")).unwrap(), b"2");
        assert_eq!(fs::read(out).unwrap(), b"1");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn dir_copy_recursive_and_not_into_self() {
        let d = tmp("tree");
        fs::create_dir_all(d.join("src").join("sub")).unwrap();
        fs::write(d.join("src").join("sub").join("f"), b"x").unwrap();
        let out = transfer(Kind::Copy, &d.join("src"), &d).unwrap();
        assert_eq!(out.file_name().unwrap(), "src (2)");
        assert!(out.join("sub").join("f").exists());
        assert!(transfer(Kind::Copy, &d.join("src"), &d.join("src").join("sub")).is_err());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn rename_rules() {
        let d = tmp("ren");
        fs::write(d.join("a"), b"").unwrap();
        fs::write(d.join("b"), b"").unwrap();
        assert!(rename(&d.join("a"), "b").is_err());
        assert!(rename(&d.join("a"), "x/y").is_err());
        assert!(rename(&d.join("a"), "c").is_ok());
        assert!(rename(&d.join("c"), "C").is_ok());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn new_text_file_never_overwrites() {
        let d = tmp("newtxt");
        let a = new_text_file(&d).unwrap();
        std::fs::write(&a, b"onemli").unwrap();
        let b = new_text_file(&d).unwrap();
        assert_ne!(a, b);
        assert_eq!(b.file_name().unwrap(), "Yeni Metin Belgesi (2).txt");
        assert_eq!(std::fs::read(&a).unwrap(), b"onemli", "mevcut dosya değişmedi");
        assert_eq!(std::fs::metadata(&b).unwrap().len(), 0);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn new_folder_unique() {
        let d = tmp("nf");
        let a = new_folder(&d).unwrap();
        let b = new_folder(&d).unwrap();
        assert_ne!(a, b);
        assert_eq!(b.file_name().unwrap(), "Yeni klasör (2)");
        fs::remove_dir_all(d).unwrap();
    }

    fn no_recycle(_: &[PathBuf]) -> Result<(), String> {
        Err("test: geri dönüşüm kullanılamaz".into())
    }

    #[test]
    fn engine_copy_verifies_and_keeps_both_by_default() {
        let d = tmp("eng1");
        fs::create_dir(d.join("dst")).unwrap();
        fs::write(d.join("a.bin"), vec![7u8; 3_000_000]).unwrap();
        fs::write(d.join("dst").join("a.bin"), b"eski").unwrap();
        let ctl = Ctl::default();
        let o = run(Kind::Copy, &[d.join("a.bin")], &d.join("dst"), Policy::KeepBoth, &ctl, &no_recycle);
        assert!(o.errs.is_empty(), "{:?}", o.errs);
        assert_eq!(o.verified, 1);
        assert_eq!(fs::read(d.join("dst").join("a.bin")).unwrap(), b"eski");
        assert_eq!(fs::read(d.join("dst").join("a (2).bin")).unwrap().len(), 3_000_000);
        assert_eq!(ctl.done.load(Ordering::Relaxed), 3_000_000);
        assert!(!fs::read_dir(d.join("dst")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".fe-part")));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn engine_skip_policy_leaves_everything() {
        let d = tmp("eng2");
        fs::create_dir(d.join("dst")).unwrap();
        fs::write(d.join("a.txt"), b"yeni").unwrap();
        fs::write(d.join("dst").join("a.txt"), b"eski").unwrap();
        let o = run(Kind::Copy, &[d.join("a.txt")], &d.join("dst"), Policy::Skip, &Ctl::default(), &no_recycle);
        assert_eq!(o.skipped, 1);
        assert_eq!(fs::read(d.join("dst").join("a.txt")).unwrap(), b"eski");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn engine_replace_refuses_when_old_cannot_be_recycled() {
        let d = tmp("eng3");
        fs::create_dir(d.join("dst")).unwrap();
        fs::write(d.join("a.txt"), b"yeni").unwrap();
        fs::write(d.join("dst").join("a.txt"), b"eski").unwrap();
        let o = run(Kind::Copy, &[d.join("a.txt")], &d.join("dst"), Policy::Replace, &Ctl::default(), &no_recycle);
        assert_eq!(o.errs.len(), 1);
        assert_eq!(fs::read(d.join("dst").join("a.txt")).unwrap(), b"eski", "eski dosya korunmalı");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn engine_cancel_removes_partial_and_keeps_source() {
        let d = tmp("eng4");
        fs::create_dir(d.join("dst")).unwrap();
        fs::write(d.join("big.bin"), vec![1u8; 5_000_000]).unwrap();
        let ctl = Ctl::default();
        ctl.cancel.store(true, Ordering::Relaxed);
        let o = run(Kind::Copy, &[d.join("big.bin")], &d.join("dst"), Policy::KeepBoth, &ctl, &no_recycle);
        assert!(o.cancelled);
        assert!(d.join("big.bin").exists(), "kaynak korunmalı");
        assert_eq!(fs::read_dir(d.join("dst")).unwrap().count(), 0, "yarım dosya kalmamalı");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn engine_cross_volume_move_keeps_source_if_recycle_fails() {
        // Farklı sürücü simülasyonu: aynı sürücüde de kopyala+doğrula yolunu zorlamak için doğrudan copy_tree_verified.
        let d = tmp("eng5");
        fs::create_dir(d.join("dst")).unwrap();
        fs::create_dir_all(d.join("k").join("alt")).unwrap();
        fs::write(d.join("k").join("alt").join("f.txt"), b"icerik").unwrap();
        let mut o = Outcome::default();
        copy_tree_verified(&d.join("k"), &d.join("dst").join("k"), &Ctl::default(), &mut o).unwrap();
        assert_eq!(fs::read(d.join("dst").join("k").join("alt").join("f.txt")).unwrap(), b"icerik");
        assert!(d.join("k").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn conflicts_detects_existing_names() {
        let d = tmp("conf");
        fs::create_dir(d.join("dst")).unwrap();
        fs::write(d.join("a"), b"").unwrap();
        fs::write(d.join("b"), b"").unwrap();
        fs::write(d.join("dst").join("a"), b"").unwrap();
        assert_eq!(conflicts(Kind::Copy, &[d.join("a"), d.join("b")], &d.join("dst")), vec!["a".to_string()]);
        fs::remove_dir_all(d).unwrap();
    }

    // ───── Sağlamlık senaryoları: iptal, çakışma, erişim engeli, disk alanı ─────

    fn tree_files(d: &Path) -> Vec<String> {
        let mut v = vec![];
        fn walk(p: &Path, base: &Path, v: &mut Vec<String>) {
            for e in fs::read_dir(p).unwrap().flatten() {
                let rel = e.path().strip_prefix(base).unwrap().display().to_string();
                v.push(rel);
                if e.path().is_dir() {
                    walk(&e.path(), base, v);
                }
            }
        }
        walk(d, d, &mut v);
        v.sort();
        v
    }

    #[test]
    fn cancel_mid_copy_rolls_back_and_keeps_source() {
        let d = tmp("cx1");
        fs::create_dir(d.join("dst")).unwrap();
        fs::write(d.join("big.bin"), vec![9u8; 80_000_000]).unwrap();
        let ctl = std::sync::Arc::new(Ctl::default());
        let c2 = ctl.clone();
        let h = std::thread::spawn(move || {
            while c2.done.load(Ordering::Relaxed) < 4_000_000 {
                std::thread::yield_now();
            }
            c2.cancel.store(true, Ordering::Relaxed);
        });
        let o = run(Kind::Copy, &[d.join("big.bin")], &d.join("dst"), Policy::KeepBoth, &ctl, &no_recycle);
        h.join().unwrap();
        assert!(o.cancelled);
        assert_eq!(fs::metadata(d.join("big.bin")).unwrap().len(), 80_000_000);
        assert!(tree_files(&d.join("dst")).is_empty(), "{:?}", tree_files(&d.join("dst")));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn cancel_mid_tree_removes_only_what_it_created() {
        let d = tmp("cx2");
        fs::create_dir_all(d.join("dst").join("k")).unwrap();
        fs::write(d.join("dst").join("k").join("onceden.txt"), b"benim").unwrap();
        fs::create_dir_all(d.join("src").join("k").join("alt")).unwrap();
        for i in 0..3 {
            fs::write(d.join("src").join("k").join("alt").join(format!("f{i}.bin")), vec![1u8; 20_000_000]).unwrap();
        }
        let ctl = std::sync::Arc::new(Ctl::default());
        let c2 = ctl.clone();
        let h = std::thread::spawn(move || {
            while c2.done.load(Ordering::Relaxed) < 25_000_000 {
                std::thread::yield_now();
            }
            c2.cancel.store(true, Ordering::Relaxed);
        });
        // k hedefte var: KeepBoth -> "k (2)" oluşur; iptalde o ağaç tamamen geri alınır, "k" a dokunulmaz.
        let o = run(Kind::Copy, &[d.join("src").join("k")], &d.join("dst"), Policy::KeepBoth, &ctl, &no_recycle);
        h.join().unwrap();
        assert!(o.cancelled);
        assert_eq!(tree_files(&d.join("dst")), vec!["k".to_string(), "k\\onceden.txt".to_string()]);
        assert_eq!(fs::read(d.join("dst").join("k").join("onceden.txt")).unwrap(), b"benim");
        assert_eq!(fs::read_dir(d.join("src").join("k").join("alt")).unwrap().count(), 3);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn replace_with_working_bin_moves_old_aside_then_writes_new() {
        let d = tmp("cx3");
        fs::create_dir_all(d.join("dst")).unwrap();
        fs::create_dir(d.join("bin")).unwrap();
        fs::write(d.join("a.txt"), b"yeni").unwrap();
        fs::write(d.join("dst").join("a.txt"), b"eski").unwrap();
        let bin = d.join("bin");
        let fake = move |v: &[PathBuf]| -> Result<(), String> {
            for p in v {
                fs::rename(p, bin.join("kurtarilan_a.txt")).map_err(|e| e.to_string())?;
            }
            Ok(())
        };
        let o = run(Kind::Copy, &[d.join("a.txt")], &d.join("dst"), Policy::Replace, &Ctl::default(), &fake);
        assert!(o.errs.is_empty(), "{:?}", o.errs);
        assert_eq!(fs::read(d.join("dst").join("a.txt")).unwrap(), b"yeni");
        assert_eq!(fs::read(d.join("bin").join("kurtarilan_a.txt")).unwrap(), b"eski");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn locked_source_fails_that_item_only() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = tmp("cx4");
        fs::create_dir(d.join("dst")).unwrap();
        fs::write(d.join("kilitli.txt"), b"k").unwrap();
        fs::write(d.join("serbest.txt"), b"s").unwrap();
        let _lock = OpenOptions::new().read(true).write(true).share_mode(0).open(d.join("kilitli.txt")).unwrap();
        let o = run(Kind::Copy, &[d.join("kilitli.txt"), d.join("serbest.txt")], &d.join("dst"), Policy::KeepBoth, &Ctl::default(), &no_recycle);
        assert_eq!(o.errs.len(), 1, "{:?}", o.errs);
        assert!(o.errs[0].starts_with("kilitli.txt"));
        assert_eq!(tree_files(&d.join("dst")), vec!["serbest.txt".to_string()]);
        assert!(d.join("kilitli.txt").exists());
        drop(_lock);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn denied_destination_fails_cleanly_and_keeps_source() {
        struct Restore(PathBuf, String);
        impl Drop for Restore {
            fn drop(&mut self) {
                let _ = std::process::Command::new("icacls").arg(&self.0).args(["/remove:d", &self.1]).output();
            }
        }
        let d = tmp("cx5");
        fs::create_dir(d.join("dst")).unwrap();
        fs::write(d.join("a.txt"), b"a").unwrap();
        let user = std::env::var("USERNAME").unwrap_or_default();
        let ok = std::process::Command::new("icacls").arg(d.join("dst")).args(["/deny", &format!("{user}:(OI)(CI)(WD,AD)")]).output().map(|o| o.status.success()).unwrap_or(false);
        let _g = Restore(d.join("dst"), user);
        if !ok {
            eprintln!("icacls kullanılamadı; test atlandı");
            fs::remove_dir_all(d).unwrap();
            return;
        }
        let o = run(Kind::Copy, &[d.join("a.txt")], &d.join("dst"), Policy::KeepBoth, &Ctl::default(), &no_recycle);
        assert_eq!(o.errs.len(), 1, "erişim engeli hata olarak bildirilmeli: {o:?}");
        assert!(d.join("a.txt").exists());
        drop(_g);
        assert!(tree_files(&d.join("dst")).is_empty());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn insufficient_space_refuses_before_writing() {
        let d = tmp("cx6");
        fs::create_dir(d.join("dst")).unwrap();
        fs::write(d.join("a.bin"), vec![0u8; 1000]).unwrap();
        let o = run_with_free(Kind::Copy, &[d.join("a.bin")], &d.join("dst"), Policy::KeepBoth, &Ctl::default(), &no_recycle, Some(999));
        assert_eq!(o.errs.len(), 1);
        assert!(o.errs[0].contains("Yetersiz disk alanı"));
        assert!(tree_files(&d.join("dst")).is_empty());
        let ok = run_with_free(Kind::Copy, &[d.join("a.bin")], &d.join("dst"), Policy::KeepBoth, &Ctl::default(), &no_recycle, Some(1000));
        assert!(ok.errs.is_empty());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn real_disk_free_check_with_sparse_file() {
        // Seyrek (sparse) 8 TB'lık dosya: diskte yer tutmaz ama mantıksal boyutu boş alanı aşar.
        let d = tmp("cx7");
        fs::create_dir(d.join("dst")).unwrap();
        let f = d.join("dev.bin");
        fs::write(&f, b"x").unwrap();
        let sparse = std::process::Command::new("fsutil").args(["sparse", "setflag"]).arg(&f).output().map(|o| o.status.success()).unwrap_or(false);
        if !sparse || OpenOptions::new().write(true).open(&f).and_then(|h| h.set_len(8 * 1024u64.pow(4))).is_err() {
            eprintln!("seyrek dosya oluşturulamadı; test atlandı");
            fs::remove_dir_all(d).unwrap();
            return;
        }
        let o = run(Kind::Copy, std::slice::from_ref(&f), &d.join("dst"), Policy::KeepBoth, &Ctl::default(), &no_recycle);
        assert_eq!(o.errs.len(), 1, "{o:?}");
        assert!(o.errs[0].contains("Yetersiz disk alanı"));
        assert!(tree_files(&d.join("dst")).is_empty());
        assert!(f.exists());
        fs::remove_dir_all(d).unwrap();
    }
}
