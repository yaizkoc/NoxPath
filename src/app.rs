//! Uygulama durumu ve mantığı. Çizim kodu `ui.rs` içindedir.
use crate::fsx::{self, Entry, Msg, SortCol};
use crate::icons::Icons;
use crate::ops::{self, Kind};
use crate::config::{Settings, ThemePref};
use crate::thumbs::Thumbs;
use crate::watch::Watcher;
use crate::winapi;
use crate::{config, preview, sys};
use eframe::egui::{self, Key, TextureHandle};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Debug)]
pub enum Loc {
    Home,
    Computer,
    Path(PathBuf),
}

#[derive(PartialEq, Clone, Copy)]
pub enum Mode {
    Browse,
    Search,
}

#[derive(PartialEq, Clone, Copy)]
pub enum ViewMode {
    Details,
    List,
    Icons,
}

pub struct Rename {
    pub orig: String,
    pub buf: String,
    pub focused: bool,
}

/// Boş alanda sürükleyerek çizilen seçim dikdörtgeni (başlangıç: x ekran, y içerik koordinatı).
/// Dışarıdan (başka uygulamadan) gelen sürüklemenin `drag` içindeki kaynak bölme numarası.
pub const EXT: usize = usize::MAX;

/// Sürükle-bırak türü: Ctrl = kopyala, Shift = taşı; ikisi de yoksa aynı sürücüde taşı, farklı sürücüde kopyala.
pub fn drag_kind(srcs: &[PathBuf], dst: &Path, ctrl: bool, shift: bool) -> Kind {
    if ctrl {
        Kind::Copy
    } else if shift || srcs.first().is_some_and(|s| ops::same_volume(s, dst)) {
        Kind::Move
    } else {
        Kind::Copy
    }
}

/// Bırakma geçerli mi: öğenin kendisine veya kendi altındaki klasöre olmaz; taşıma aynı klasöre anlamsızdır.
pub fn can_drop(srcs: &[PathBuf], dst: &Path, copy: bool) -> bool {
    !srcs.is_empty() && !srcs.iter().any(|s| s == dst || (s.is_dir() && dst.starts_with(s))) && (copy || srcs.iter().any(|s| s.parent() != Some(dst)))
}

pub struct Band {
    pub start: egui::Pos2,
    pub base: HashSet<String>,
}

pub struct Tab {
    /// Son çizilen liste alanı, hücre genişliği (0 = ayrıntılar), satır/hücre yüksekliği.
    pub lay: (egui::Rect, f32, f32),
    pub band: Option<Band>,
    pub loc: Loc,
    pub back: Vec<Loc>,
    pub fwd: Vec<Loc>,
    pub editing: bool,
    pub addr: String,
    pub addr_err: bool,
    pub addr_focus: bool,
    pub entries: Vec<Entry>,
    pub view: Option<Vec<u32>>,
    pub filter: String,
    pub rx: Option<Receiver<Msg>>,
    pub cancel: Arc<AtomicBool>,
    pub loading: bool,
    pub err: Option<String>,
    pub mode: Mode,
    pub sel: HashSet<String>,
    pub anchor: Option<usize>,
    pub cursor: Option<usize>,
    pub sort: (SortCol, bool),
    pub rename: Option<Rename>,
    pub pending_select: Option<String>,
    pub pending_rename: bool,
    pub scroll_to: Option<usize>,
    pub scroll_y: f32,
    pub view_h: f32,
    pub view_mode: ViewMode,
    pub cols: usize,
    pub hidden: bool,
    pub started: Instant,
    pub first_rows_ms: Option<f64>,
    pub final_ms: Option<f64>,
    pub filter_us: Option<u128>,
    pub sort_ms: Option<f64>,
    pub restore_scroll: Option<f32>,
    pub quiet_rx: Option<Receiver<Msg>>,
    pub sort_rx: Option<Receiver<Vec<fsx::Entry>>>,
}

impl Tab {
    pub fn new(ctx: &egui::Context, loc: Loc, hidden: bool) -> Self {
        let mut t = Tab {
            loc: Loc::Home,
            back: vec![],
            fwd: vec![],
            editing: false,
            addr: String::new(),
            addr_err: false,
            addr_focus: false,
            entries: vec![],
            view: None,
            filter: String::new(),
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            loading: false,
            err: None,
            mode: Mode::Browse,
            sel: HashSet::new(),
            anchor: None,
            cursor: None,
            sort: (SortCol::Name, true),
            rename: None,
            pending_select: None,
            pending_rename: false,
            scroll_to: None,
            scroll_y: 0.0,
            view_h: 400.0,
            view_mode: ViewMode::Details,
            cols: 1,
            lay: (egui::Rect::NOTHING, 0.0, 0.0),
            band: None,
            hidden,
            started: Instant::now(),
            first_rows_ms: None,
            final_ms: None,
            filter_us: None,
            sort_ms: None,
            restore_scroll: None,
            quiet_rx: None,
            sort_rx: None,
        };
        t.go(ctx, loc, false);
        t
    }

    pub fn path(&self) -> Option<&Path> {
        if let Loc::Path(p) = &self.loc { Some(p) } else { None }
    }

    pub fn title(&self) -> String {
        match &self.loc {
            Loc::Home => "Ana Sayfa".into(),
            Loc::Computer => "Bu Bilgisayar".into(),
            Loc::Path(p) => p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string()),
        }
    }

    fn reset_load(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::new(AtomicBool::new(false));
        self.rx = None;
        self.sort_rx = None;
        self.quiet_rx = None;
        self.entries = vec![];
        self.view = None;
        self.sel.clear();
        self.anchor = None;
        self.cursor = None;
        self.rename = None;
        self.err = None;
        self.scroll_y = 0.0;
        self.started = Instant::now();
        self.first_rows_ms = None;
        self.final_ms = None;
    }

    pub fn go(&mut self, ctx: &egui::Context, loc: Loc, push: bool) {
        if push && loc != self.loc {
            self.back.push(self.loc.clone());
            self.fwd.clear();
        }
        self.reset_load();
        self.filter.clear();
        self.mode = Mode::Browse;
        self.editing = false;
        self.addr_err = false;
        self.loc = loc;
        self.addr = self.path().map(|p| p.display().to_string()).unwrap_or_default();
        self.loading = false;
        if let Loc::Path(p) = self.loc.clone() {
            let (tx, rx) = channel();
            self.rx = Some(rx);
            self.loading = true;
            let (c, cx, h, so) = (self.cancel.clone(), ctx.clone(), self.hidden, self.sort);
            std::thread::spawn(move || fsx::list_dir(p, h, so, c, tx, move || cx.request_repaint()));
        }
    }

    /// Aynı konumu yeniden yükler; filtre korunur.
    pub fn reload(&mut self, ctx: &egui::Context) {
        let (l, f) = (self.loc.clone(), std::mem::take(&mut self.filter));
        self.go(ctx, l, false);
        self.filter = f;
    }

    pub fn deep_search(&mut self, ctx: &egui::Context) {
        let (Some(root), false) = (self.path().map(|p| p.to_path_buf()), self.filter.trim().is_empty()) else { return };
        let q = self.filter.trim().to_string();
        self.reset_load();
        self.mode = Mode::Search;
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.loading = true;
        let (c, cx, h) = (self.cancel.clone(), ctx.clone(), self.hidden);
        std::thread::spawn(move || fsx::search(root, q, h, c, tx, move || cx.request_repaint()));
    }

    pub fn poll(&mut self) {
        self.poll_sort();
        let Some(rx) = &self.rx else { return };
        let mut changed = false;
        let mut finalized = false;
        loop {
            match rx.try_recv() {
                Ok(m) => {
                    changed = true;
                    let ms = self.started.elapsed().as_secs_f64() * 1000.0;
                    match m {
                        Msg::Preview(v) => {
                            self.first_rows_ms.get_or_insert(ms);
                            self.entries = v;
                        }
                        Msg::Batch(v) => {
                            self.first_rows_ms.get_or_insert(ms);
                            self.entries.extend(v);
                        }
                        Msg::Final(v) => {
                            self.first_rows_ms.get_or_insert(ms);
                            self.final_ms = Some(ms);
                            self.entries = v;
                            self.loading = false;
                            finalized = true;
                        }
                        Msg::Done => {
                            self.final_ms = Some(ms);
                            self.loading = false;
                        }
                        Msg::Error(e) => {
                            self.err = Some(e);
                            self.loading = false;
                        }
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.rx = None;
                    self.loading = false;
                    break;
                }
            }
        }
        if changed && self.mode == Mode::Browse {
            self.recompute_view();
        }
        if finalized && let Some(n) = self.pending_select.take() {
            if let Some(i) = self.entries.iter().position(|e| e.name == n) {
                self.sel = HashSet::from([n.clone()]);
                self.anchor = Some(i);
                self.cursor = Some(i);
                self.scroll_to = self.view_pos(i);
                if std::mem::take(&mut self.pending_rename) {
                    self.rename = Some(Rename { orig: n.clone(), buf: n, focused: false });
                }
            }
            self.pending_rename = false;
        }
    }

    pub fn recompute_view(&mut self) {
        let t = Instant::now();
        let q = self.filter.trim().to_lowercase();
        self.view = if q.is_empty() {
            None
        } else {
            Some(self.entries.iter().enumerate().filter(|(_, e)| e.name.to_lowercase().contains(&q)).map(|(i, _)| i as u32).collect())
        };
        self.filter_us = Some(t.elapsed().as_micros());
    }

    /// Başlık tıklaması: büyük listeler arka plan iş parçacığında sıralanır (arayüz donmaz).
    pub fn apply_sort(&mut self, ctx: &egui::Context, col: SortCol, asc: bool) {
        if self.entries.len() < BG_SORT_MIN {
            return self.apply_sort_now(col, asc);
        }
        let t = Instant::now();
        self.sort = (col, asc);
        let mut v = self.entries.clone();
        let (tx, rx) = channel();
        self.sort_rx = Some(rx);
        let cx = ctx.clone();
        std::thread::spawn(move || {
            fsx::sort_by(&mut v, col, asc);
            let _ = tx.send(v);
            cx.request_repaint();
        });
        self.sort_ms = Some(t.elapsed().as_secs_f64() * 1000.0); // arayüzün bloke olduğu süre (kopya)
    }

    pub fn apply_sort_now(&mut self, col: SortCol, asc: bool) {
        let t = Instant::now();
        self.sort = (col, asc);
        self.sort_rx = None;
        fsx::sort_by(&mut self.entries, col, asc);
        self.anchor = None;
        self.cursor = None;
        self.recompute_view();
        self.sort_ms = Some(t.elapsed().as_secs_f64() * 1000.0);
    }

    /// Dış değişiklik sonrası sessiz yenileme: ekranı boşaltmadan arka planda listeler,
    /// yalnızca içerik gerçekten değiştiyse yerine koyar (seçim, kaydırma, açık menüler bozulmaz).
    pub fn quiet_reload(&mut self, ctx: &egui::Context) {
        let Loc::Path(p) = self.loc.clone() else { return };
        if self.mode != Mode::Browse || self.loading {
            return;
        }
        let (tx, rx) = channel();
        self.quiet_rx = Some(rx);
        let (c, cx, h, so) = (self.cancel.clone(), ctx.clone(), self.hidden, self.sort);
        std::thread::spawn(move || fsx::list_dir(p, h, so, c, tx, move || cx.request_repaint()));
    }

    fn poll_quiet(&mut self) {
        let Some(rx) = &self.quiet_rx else { return };
        loop {
            match rx.try_recv() {
                Ok(Msg::Final(v)) => {
                    self.quiet_rx = None;
                    if v != self.entries {
                        self.entries = v;
                        let names: HashSet<&str> = self.entries.iter().map(|e| e.name.as_str()).collect();
                        self.sel.retain(|n| names.contains(n.as_str()));
                        self.anchor = None;
                        self.cursor = None;
                        self.recompute_view();
                    }
                    return;
                }
                Ok(_) => {}
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.quiet_rx = None;
                    return;
                }
            }
        }
    }

    fn poll_sort(&mut self) {
        self.poll_quiet();
        if let Some(rx) = &self.sort_rx
            && let Ok(v) = rx.try_recv()
        {
            self.sort_rx = None;
            self.entries = v;
            self.anchor = None;
            self.cursor = None;
            self.recompute_view();
        }
    }

    pub fn count(&self) -> usize {
        self.view.as_ref().map_or(self.entries.len(), |v| v.len())
    }

    pub fn entry_at(&self, pos: usize) -> usize {
        self.view.as_ref().map_or(pos, |v| v[pos] as usize)
    }

    pub fn view_pos(&self, idx: usize) -> Option<usize> {
        match &self.view {
            None => Some(idx),
            Some(v) => v.binary_search(&(idx as u32)).ok(),
        }
    }

    pub fn sel_paths(&self) -> Vec<PathBuf> {
        let Some(root) = self.path() else { return vec![] };
        self.sel.iter().map(|n| root.join(n)).collect()
    }

    pub fn select_only(&mut self, idx: usize) {
        self.sel.clear();
        self.sel.insert(self.entries[idx].name.clone());
        self.anchor = Some(idx);
        self.cursor = Some(idx);
    }

    pub fn select_all(&mut self) {
        let n = self.count();
        self.sel = (0..n).map(|p| self.entries[self.entry_at(p)].name.clone()).collect();
    }

    /// Fare/klavye ile seçim. `ctrl` aç/kapa, `shift` aralık.
    pub fn click_select(&mut self, idx: usize, ctrl: bool, shift: bool) {
        if shift && let (Some(a), Some(b)) = (self.anchor.and_then(|a| self.view_pos(a)), self.view_pos(idx)) {
            let (lo, hi) = (a.min(b), a.max(b));
            if !ctrl {
                self.sel.clear();
            }
            for p in lo..=hi {
                self.sel.insert(self.entries[self.entry_at(p)].name.clone());
            }
            self.cursor = Some(idx);
        } else if ctrl {
            let n = self.entries[idx].name.clone();
            if !self.sel.remove(&n) {
                self.sel.insert(n);
            }
            self.anchor = Some(idx);
            self.cursor = Some(idx);
        } else {
            self.select_only(idx);
        }
    }

    pub fn move_cursor(&mut self, delta: isize, extend: bool) {
        let n = self.count() as isize;
        if n == 0 {
            return;
        }
        let cur = self.cursor.and_then(|c| self.view_pos(c)).map(|p| p as isize);
        let np = match cur {
            Some(p) => (p + delta).clamp(0, n - 1),
            None => {
                if delta >= 0 {
                    0
                } else {
                    n - 1
                }
            }
        } as usize;
        let idx = self.entry_at(np);
        self.click_select(idx, false, extend);
        self.scroll_to = Some(np);
    }
}

pub enum Action {
    Nav(usize, Loc),
    Back(usize),
    Fwd(usize),
    Up(usize),
    Refresh(usize),
    Open(PathBuf),
    NewTab(usize, Loc),
    CloseTab(usize, usize),
    Switch(usize, usize),
    DeepSearch(usize),
    ReBrowse(usize),
    Sort(usize, SortCol),
    SetView(ViewMode),
    Copy,
    Cut,
    Paste,
    PasteInto(PathBuf),
    StartRename,
    RenameCommit(usize, String, String),
    NewFolder,
    NewFile,
    SelectAll,
    ToggleFav(PathBuf),
    CopyPath,
    Drop(PathBuf, bool, bool),
    CopyToOther(Kind),
    ToggleHidden,
    Delete,
    Properties,
}

/// Bu girdi sayısından büyük listeler arka planda sıralanır.
const BG_SORT_MIN: usize = 20_000;

pub struct JobDone {
    pub out: ops::Outcome,
    pub dirs: Vec<PathBuf>,
    pub kind: Kind,
}

pub struct Job {
    pub rx: Receiver<JobDone>,
    pub label: String,
    pub ctl: Arc<ops::Ctl>,
    pub started: Instant,
}

/// Çakışma onayı bekleyen aktarım.
pub struct PendingXfer {
    pub kind: Kind,
    pub srcs: Vec<PathBuf>,
    pub dst: PathBuf,
    pub conflicts: Vec<String>,
}

pub struct Pane {
    pub tabs: Vec<Tab>,
    pub active: usize,
}

pub struct Recent {
    pub name: String,
    pub path: PathBuf,
    pub mtime: u64,
}

pub struct Preview {
    pub path: Option<PathBuf>,
    pub tex: Option<TextureHandle>,
    pub dims: (u32, u32),
    pub text: Option<String>,
    pub loading: bool,
    pub tx: Sender<preview::Result>,
    pub rx: Receiver<preview::Result>,
}

pub struct Tree {
    pub children: HashMap<PathBuf, Vec<PathBuf>>,
    pub open: HashSet<PathBuf>,
    pub pending: HashSet<PathBuf>,
    pub tx: Sender<(PathBuf, Vec<PathBuf>)>,
    pub rx: Receiver<(PathBuf, Vec<PathBuf>)>,
    pub computer_open: bool,
}

pub struct App {
    pub panes: Vec<Pane>,
    pub focus: usize,
    pub dual: bool,
    pub drives: Vec<sys::Drive>,
    pub quick: Vec<(String, PathBuf)>,
    pub favs: Vec<PathBuf>,
    pub recents: Vec<Recent>,
    recents_rx: Option<Receiver<Vec<Recent>>>,
    pub icons: Icons,
    pub clipboard: Option<(Kind, Vec<PathBuf>)>,
    pub job: Option<Job>,
    pub settings: Settings,
    pub settings_open: bool,
    /// Varsayılan klasör yöneticisi durumu (ayarlar açıkken önbellek) ve onay penceresi.
    pub integ: Option<crate::integration::Status>,
    pub confirm_integ: bool,
    /// Eski FastExplorer entegrasyonu bulundu; kullanıcıya taşıma sorulur.
    pub legacy_integ: bool,
    theme_applied: bool,
    pub frame_ms: f64,
    glass_applied: bool,
    pub ext_reloads: u32,
    pub thumbs: Thumbs,
    watcher: Watcher,
    dirty: HashMap<PathBuf, Instant>,
    pub pending: Option<PendingXfer>,
    pub confirm_del: Option<Vec<PathBuf>>,
    pub sys_clip: bool,
    sys_clip_t: Instant,
    pub toast: Option<(String, Instant, bool)>,
    pub drag: Option<(usize, Vec<PathBuf>)>,
    pub drop_target: Option<PathBuf>,
    dnd_ready: bool,
    ext_drop: Option<crate::dnd::Dropped>,
    pub sidebar_open: bool,
    pub preview_open: bool,
    pub show_hidden: bool,
    pub prev: Preview,
    pub tree: Tree,
    pub actions: Vec<Action>,
    pub focus_search: bool,
    pub was_typing: bool,
    pub probe: Option<Probe>,
    #[cfg(feature = "testkit")]
    pub kit: Option<crate::testkit::Kit>,
    pub probe_scroll: Option<f32>,
    pub mem: (f64, f64),
}

pub struct Probe {
    pub start: Instant,
    pub dir: PathBuf,
    pub out: PathBuf,
    phase: u8,
    first_frame_ms: f64,
    scroll_sum: f64,
    scroll_max: f64,
    scroll_n: u32,
    load: (f64, f64),
    entries: usize,
    filter_us: u128,
    sort_ms: (f64, f64, f64),
}

impl Probe {
    pub fn from_env(start: Instant) -> Option<Self> {
        // Ölçüm kipi yalnızca test derlemesinde vardır; normal sürüm ortam değişkenine bakmaz.
        if !cfg!(feature = "testkit") {
            return None;
        }
        let out = std::env::var_os("FE_PROBE_OUT")?;
        let dir = std::env::var_os("FE_PROBE_DIR")?;
        Some(Probe {
            start,
            dir: dir.into(),
            out: out.into(),
            phase: 0,
            first_frame_ms: 0.0,
            scroll_sum: 0.0,
            scroll_max: 0.0,
            scroll_n: 0,
            load: (0.0, 0.0),
            entries: 0,
            filter_us: 0,
            sort_ms: (0.0, 0.0, 0.0),
        })
    }
}

fn load_recents(wake: egui::Context) -> Receiver<Vec<Recent>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut v = vec![];
        if let Some(a) = std::env::var_os("APPDATA") {
            let d = PathBuf::from(a).join("Microsoft\\Windows\\Recent");
            if let Ok(rd) = std::fs::read_dir(d) {
                for de in rd.flatten() {
                    let n = de.file_name().to_string_lossy().into_owned();
                    let Some(stem) = n.strip_suffix(".lnk") else { continue };
                    if stem.starts_with("ms-") {
                        continue; // sistem protokol kayıtları (kullanıcı dosyası değil)
                    }
                    use std::os::windows::fs::MetadataExt;
                    let m = de.metadata().map(|m| m.last_write_time()).unwrap_or(0);
                    v.push(Recent { name: stem.to_string(), path: de.path(), mtime: m });
                }
            }
        }
        v.sort_by_key(|r| std::cmp::Reverse(r.mtime));
        v.truncate(30);
        let _ = tx.send(v);
        wake.request_repaint();
    });
    rx
}

pub fn dir_children(p: &Path) -> Vec<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    let mut v: Vec<PathBuf> = std::fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|de| de.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false))
        .filter(|de| de.metadata().map(|m| m.file_attributes() & 0x6 == 0).unwrap_or(false))
        .map(|de| de.path())
        .collect();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    v
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, probe: Option<Probe>, args: Vec<PathBuf>) -> Self {
        let ctx = &cc.egui_ctx;
        let settings = Settings::load();
        crate::theme::setup(ctx);
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
        // OneDrive klasör yönlendirmesi olan kullanıcılar için ikinci aday.
        let bases: Vec<PathBuf> = [home, std::env::var_os("OneDrive").map(PathBuf::from)].into_iter().flatten().collect();
        // Gerçek konumlar (OneDrive yönlendirmesi dahil) SHGetKnownFolderPath'tan gelir; olmazsa eski yöntem.
        let mut quick: Vec<(String, PathBuf)> = winapi::known_folders();
        if quick.is_empty() {
            quick = [("Masaüstü", "Desktop"), ("Belgeler", "Documents"), ("İndirilenler", "Downloads"), ("Resimler", "Pictures"), ("Müzik", "Music"), ("Videolar", "Videos")]
                .into_iter()
                .filter_map(|(n, d)| bases.iter().map(|b| b.join(d)).find(|p| p.is_dir()).map(|p| (n.to_string(), p)))
                .collect();
        }
        let mut tabs: Vec<Tab> = vec![];
        for a in &args {
            if a.as_os_str() == "--computer" {
                tabs.push(Tab::new(ctx, Loc::Computer, settings.show_hidden));
                continue;
            }
            let p = std::path::absolute(a).unwrap_or_else(|_| a.clone());
            if p.is_dir() {
                tabs.push(Tab::new(ctx, Loc::Path(p), settings.show_hidden));
            } else if p.is_file()
                && let Some(par) = p.parent()
            {
                let mut t = Tab::new(ctx, Loc::Path(par.to_path_buf()), settings.show_hidden);
                t.pending_select = p.file_name().map(|n| n.to_string_lossy().into_owned());
                tabs.push(t);
            }
        }
        if tabs.is_empty() {
            tabs.push(Tab::new(ctx, if probe.is_some() { Loc::Computer } else { Loc::Home }, settings.show_hidden));
        }
        let (ptx, prx) = channel();
        let (ttx, trx) = channel();
        // Yalnızca görsel doğrulama için: FE_DEMO="icons,dual,preview,select=ad"
        let demo = if cfg!(feature = "testkit") { std::env::var("FE_DEMO").unwrap_or_default() } else { String::new() };
        for part in demo.split(',') {
            let t = &mut tabs[0];
            match part {
                "icons" => t.view_mode = ViewMode::Icons,
                "list" => t.view_mode = ViewMode::List,
                s if s.starts_with("select=") => t.pending_select = Some(s[7..].to_string()),
                _ => {}
            }
        }
        App {
            panes: vec![Pane { tabs, active: 0 }],
            focus: 0,
            dual: demo.contains("dual"),
            drives: sys::drives(),
            quick,
            favs: config::load_favorites(),
            recents: vec![],
            recents_rx: Some(load_recents(ctx.clone())),
            icons: Icons::new(ctx),
            clipboard: None,
            pending: None,
            confirm_del: None,
            sys_clip: false,
            sys_clip_t: Instant::now(),
            job: None,
            settings: settings.clone(),
            settings_open: false,
            integ: None,
            confirm_integ: false,
            legacy_integ: crate::integration::legacy_present(&crate::integration::Root::legacy()),
            theme_applied: false,
            frame_ms: 0.0,
            glass_applied: false,
            ext_reloads: 0,
            thumbs: Thumbs::new(ctx),
            watcher: Watcher::new(ctx),
            dirty: HashMap::new(),
            toast: None,
            drag: None,
            drop_target: None,
            dnd_ready: false,
            ext_drop: None,
            sidebar_open: true,
            preview_open: demo.contains("preview"),
            show_hidden: settings.show_hidden,
            prev: Preview { path: None, tex: None, dims: (0, 0), text: None, loading: false, tx: ptx, rx: prx },
            tree: Tree { children: HashMap::new(), open: HashSet::new(), pending: HashSet::new(), tx: ttx, rx: trx, computer_open: true },
            actions: vec![],
            focus_search: false,
            was_typing: false,
            probe,
            #[cfg(feature = "testkit")]
            kit: crate::testkit::Kit::from_env(),
            probe_scroll: None,
            mem: (0.0, 0.0),
        }
    }

    pub fn tab(&self, pane: usize) -> &Tab {
        let p = &self.panes[pane.min(self.panes.len() - 1)];
        &p.tabs[p.active]
    }

    pub fn tab_mut(&mut self, pane: usize) -> &mut Tab {
        let i = pane.min(self.panes.len() - 1);
        let p = &mut self.panes[i];
        &mut p.tabs[p.active]
    }

    pub fn say(&mut self, msg: impl Into<String>, err: bool) {
        self.toast = Some((msg.into(), Instant::now(), err));
    }

    pub fn toggle_tree(&mut self, ctx: &egui::Context, p: &Path) {
        if !self.tree.open.remove(p) {
            self.tree.open.insert(p.to_path_buf());
            self.load_tree_children(ctx, p);
        }
    }

    fn load_tree_children(&mut self, ctx: &egui::Context, p: &Path) {
        if !self.tree.children.contains_key(p) && self.tree.pending.insert(p.to_path_buf()) {
            let (tx, cx, pp) = (self.tree.tx.clone(), ctx.clone(), p.to_path_buf());
            std::thread::spawn(move || {
                let c = dir_children(&pp);
                let _ = tx.send((pp, c));
                cx.request_repaint();
            });
        }
    }

    /// Çerçevesiz pencere: dört kenar ve dört köşeden boyutlandırma (imleç + BeginResize).
    fn edge_resize(&self, ctx: &egui::Context) {
        use egui::viewport::ResizeDirection as D;
        let r = ctx.content_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let (e, c) = (5.0, 12.0);
        let (l, rt, t, b) = (pos.x - r.left() < e, r.right() - pos.x < e, pos.y - r.top() < e, r.bottom() - pos.y < e);
        let (lc, rc, tc, bc) = (pos.x - r.left() < c, r.right() - pos.x < c, pos.y - r.top() < c, r.bottom() - pos.y < c);
        let dir = match (l || rt || t || b, l, rt, t, b) {
            (false, ..) => None,
            _ if (l && bc) || (b && lc) => Some(D::SouthWest),
            _ if (rt && bc) || (b && rc) => Some(D::SouthEast),
            _ if (l && tc) || (t && lc) => Some(D::NorthWest),
            _ if (rt && tc) || (t && rc) => Some(D::NorthEast),
            _ if l => Some(D::West),
            _ if rt => Some(D::East),
            _ if t => Some(D::North),
            _ => Some(D::South),
        };
        let Some(d) = dir else { return };
        ctx.set_cursor_icon(match d {
            D::West | D::East => egui::CursorIcon::ResizeHorizontal,
            D::North | D::South => egui::CursorIcon::ResizeVertical,
            D::NorthWest | D::SouthEast => egui::CursorIcon::ResizeNwSe,
            D::NorthEast | D::SouthWest => egui::CursorIcon::ResizeNeSw,
        });
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
        }
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        let light = match self.settings.theme {
            ThemePref::Dark => false,
            ThemePref::Light => true,
            ThemePref::System => ctx.system_theme() == Some(egui::Theme::Light),
        };
        let glass = self.settings.glass && crate::theme::transparent_window();
        crate::theme::set_animations(self.settings.animations);
        if light != crate::theme::is_light() || !self.theme_applied || glass != self.glass_applied {
            crate::theme::set_light(light);
            crate::theme::set_glass(glass);
            crate::theme::apply_style(ctx);
            if self.theme_applied || glass {
                crate::winapi::apply_window_backdrop(glass, !light);
            }
            self.theme_applied = true;
            self.glass_applied = glass;
        }
    }

    /// Açık klasörlerdeki dış değişiklikleri (başka uygulama, Explorer) algılar ve kısa gecikmeyle yeniler.
    fn watch_dirs(&mut self, ctx: &egui::Context) {
        let mut shown: Vec<PathBuf> = vec![];
        for p in &self.panes {
            if let Some(t) = p.tabs.get(p.active)
                && let (Loc::Path(l), Mode::Browse) = (&t.loc, t.mode)
            {
                shown.push(l.clone());
            }
        }
        self.watcher.watch(shown);
        while let Ok(d) = self.watcher.changed.try_recv() {
            self.dirty.insert(d, Instant::now());
        }
        if self.job.is_some() || self.dirty.is_empty() {
            return; // aktarım sürerken bitince zaten yenilenir
        }
        let due: Vec<PathBuf> = self.dirty.iter().filter(|(_, t)| t.elapsed() > Duration::from_millis(400)).map(|(d, _)| d.clone()).collect();
        if due.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }
        for d in &due {
            self.dirty.remove(d);
        }
        self.ext_reloads += 1;
        self.refresh_dirs_keep_sel(ctx, &due);
    }

    /// Dış değişiklikte yeniden yükler; seçili adlar (hâlâ varsa) korunur.
    fn refresh_dirs_keep_sel(&mut self, ctx: &egui::Context, dirs: &[PathBuf]) {
        for p in &mut self.panes {
            for t in &mut p.tabs {
                if let Loc::Path(l) = &t.loc
                    && dirs.contains(l)
                    && t.mode == Mode::Browse
                    && t.rename.is_none()
                {
                    t.quiet_reload(ctx);
                }
            }
        }
        for d in dirs {
            self.tree.children.remove(d);
            if self.tree.open.contains(d) {
                self.load_tree_children(ctx, d);
            }
        }
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        self.apply_theme(ctx);
        self.watch_dirs(ctx);
        for p in &mut self.panes {
            for t in &mut p.tabs {
                t.poll();
            }
        }
        if let Some(rx) = &self.recents_rx
            && let Ok(v) = rx.try_recv()
        {
            self.recents = v;
            self.recents_rx = None;
        }
        while let Ok((p, c)) = self.tree.rx.try_recv() {
            self.tree.pending.remove(&p);
            self.tree.children.insert(p, c);
        }
        while let Ok(r) = self.prev.rx.try_recv() {
            if self.prev.path.as_ref() == Some(&r.path) {
                self.prev.loading = false;
                match r.content {
                    preview::Content::Image(img, d) => {
                        self.prev.tex = Some(ctx.load_texture("preview", img, egui::TextureOptions::LINEAR));
                        self.prev.dims = d;
                    }
                    preview::Content::Text(t) => self.prev.text = Some(t),
                    preview::Content::None => {}
                }
            }
        }
        let mut done = None;
        if let Some(j) = &mut self.job {
            while let Ok(d) = j.rx.try_recv() {
                done = Some(d);
            }
            ctx.request_repaint_after(Duration::from_millis(100)); // ilerleme çubuğu
        }
        if self.sys_clip_t.elapsed() > Duration::from_millis(400) {
            self.sys_clip_t = Instant::now();
            self.sys_clip = winapi::clipboard_has_files();
        }
        if let Some(d) = done {
            self.job = None;
            self.finish_job(ctx, d);
        }
        if let Some((_, t, _)) = &self.toast {
            if t.elapsed() > Duration::from_secs(7) {
                self.toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }
    }

    /// Tek seçili dosya değişince önizlemeyi (arka planda) yükler.
    fn sync_preview(&mut self, ctx: &egui::Context) {
        if !self.preview_open {
            return;
        }
        let t = self.tab(self.focus);
        let target = if t.sel.len() == 1 { t.sel_paths().into_iter().next() } else { None };
        if target != self.prev.path {
            self.prev.path = target.clone();
            self.prev.tex = None;
            self.prev.text = None;
            self.prev.loading = false;
            if let Some(p) = target
                && p.is_file()
            {
                self.prev.loading = true;
                let (tx, cx) = (self.prev.tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let content = preview::load(&p);
                    let _ = tx.send(preview::Result { path: p, content });
                    cx.request_repaint();
                });
            }
        }
    }

    /// Aktarım ister. Çakışma varsa kullanıcıya sorulur; yoksa doğrudan çalışır.
    pub fn start_job(&mut self, ctx: &egui::Context, kind: Kind, srcs: Vec<PathBuf>, dst: PathBuf) {
        if self.job.is_some() {
            self.say("Başka bir dosya işlemi sürüyor", true);
            return;
        }
        let srcs: Vec<PathBuf> = srcs.into_iter().filter(|s| s.exists()).collect();
        if srcs.is_empty() {
            self.say("Kaynak dosya bulunamadı", true);
            return;
        }
        let conflicts = ops::conflicts(kind, &srcs, &dst);
        if conflicts.is_empty() {
            self.run_job(ctx, kind, srcs, dst, ops::Policy::KeepBoth);
        } else {
            self.pending = Some(PendingXfer { kind, srcs, dst, conflicts });
        }
    }

    fn run_job(&mut self, ctx: &egui::Context, kind: Kind, srcs: Vec<PathBuf>, dst: PathBuf, policy: ops::Policy) {
        let (tx, rx) = channel();
        let label = format!("{} ({} öğe)", if kind == Kind::Copy { "Kopyalanıyor" } else { "Taşınıyor" }, srcs.len());
        let ctl = Arc::new(ops::Ctl::default());
        self.job = Some(Job { rx, label, ctl: ctl.clone(), started: Instant::now() });
        let cx = ctx.clone();
        std::thread::spawn(move || {
            let mut dirs = vec![dst.clone()];
            dirs.extend(srcs.iter().filter_map(|s| s.parent().map(|p| p.to_path_buf())));
            let out = ops::run(kind, &srcs, &dst, policy, &ctl, &winapi::recycle);
            let _ = tx.send(JobDone { out, dirs, kind });
            cx.request_repaint();
        });
    }

    fn finish_job(&mut self, ctx: &egui::Context, d: JobDone) {
        let o = &d.out;
        let verb = if d.kind == Kind::Copy { "kopyalandı" } else { "taşındı" };
        let mut msg = format!("{} öğe {verb}", o.created.len());
        if o.verified > 0 {
            msg += &format!(" ({} dosya doğrulandı)", o.verified);
        }
        if o.skipped > 0 {
            msg += &format!("; {} atlandı", o.skipped);
        }
        if o.cancelled {
            msg += "; iptal edildi (kaynak korundu, yarım dosyalar temizlendi)";
        }
        if !o.errs.is_empty() {
            msg += &format!("; hata: {}", o.errs.join(" | "));
        }
        self.say(msg, !o.errs.is_empty() || o.cancelled);
        let first = o.created.first().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
        self.refresh_dirs(ctx, &d.dirs, first);
        if d.kind == Kind::Move && !o.created.is_empty() {
            self.clipboard = None;
        }
    }

    /// Modal çakışma ve silme onayı pencereleri.
    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(p) = &self.pending {
            let mut choice: Option<Option<ops::Policy>> = None;
            egui::Window::new("Aynı adlı öğeler var").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label(format!("Hedefte {} öğe zaten var:", p.conflicts.len()));
                for n in p.conflicts.iter().take(6) {
                    ui.label(egui::RichText::new(format!("• {n}")).color(crate::theme::TXT_DIM()));
                }
                if p.conflicts.len() > 6 {
                    ui.label(format!("… ve {} öğe daha", p.conflicts.len() - 6));
                }
                ui.add_space(8.0);
                for (label, pol) in [
                    ("Her ikisini de tut", Some(ops::Policy::KeepBoth)),
                    ("Atla", Some(ops::Policy::Skip)),
                    ("Değiştir (eskisi Geri Dönüşüm Kutusu'na)", Some(ops::Policy::Replace)),
                    ("İptal", None),
                ] {
                    let r = ui.button(label);
                    crate::testkit::hot(format!("dlg:{label}"), r.rect, true);
                    if r.clicked() {
                        choice = Some(pol);
                    }
                }
            });
            if let Some(c) = choice {
                let p = self.pending.take().unwrap();
                if let Some(pol) = c {
                    self.run_job(ctx, p.kind, p.srcs, p.dst, pol);
                }
            }
        }
        if self.legacy_integ {
            let mut choice = None;
            egui::Window::new("Eski FastExplorer ayarları bulundu").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_max_width(440.0);
                ui.label("Daha önce FastExplorer adıyla \"varsayılan klasör yöneticisi\" etkinleştirilmiş. Uygulamanın adı NoxPath oldu.");
                ui.add_space(4.0);
                for t in [
                    "Taşı: eski kayıt geri alınır, NoxPath ile yeniden etkinleştirilir.",
                    "Eski kaydı geri al: yalnızca eski kayıt kaldırılır; NoxPath'te etkinleştirilmez.",
                    "Sonra: hiçbir şey değişmez (eski uygulama silindiyse klasör açma çağrıları çalışmayabilir).",
                ] {
                    ui.label(egui::RichText::new(format!("• {t}")).color(crate::theme::TXT_DIM()));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    for (label, c) in [("Taşı", 1u8), ("Eski kaydı geri al", 2), ("Sonra", 3)] {
                        let r = ui.button(label);
                        crate::testkit::hot(format!("dlg:{label}"), r.rect, true);
                        if r.clicked() {
                            choice = Some(c);
                        }
                    }
                });
            });
            if let Some(c) = choice {
                self.legacy_integ = false;
                let (legacy, live) = (crate::integration::Root::legacy(), crate::integration::Root::live());
                let exe = std::env::current_exe().unwrap_or_default();
                match c {
                    1 => match crate::integration::migrate_legacy(&legacy, &live, &exe) {
                        Ok(()) => self.say("Entegrasyon NoxPath'e taşındı", false),
                        Err(e) => self.say(format!("Taşınamadı: {e}"), true),
                    },
                    2 => match crate::integration::disable(&legacy) {
                        Ok(()) => self.say("Eski FastExplorer kaydı geri alındı", false),
                        Err(e) => self.say(format!("Geri alınamadı: {e}"), true),
                    },
                    _ => {}
                }
                self.integ = None;
            }
        } else if self.confirm_integ {
            let mut choice = None;
            egui::Window::new("Varsayılan klasör yöneticisi").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label("Klasörler ve diskler kabuk üzerinden açıldığında NoxPath kullanılacak.");
                ui.add_space(4.0);
                for t in [
                    "Yalnızca bu kullanıcı için yazılır; yönetici izni gerekmez.",
                    "Masaüstündeki/Başlat'taki \"Bu Bilgisayar\" için sağ tık menüsüne \"NoxPath ile aç\" eklenir; çift tıklama Explorer'da kalır.",
                    "Dosya türü ilişkileri, Explorer ve Defender değişmez.",
                    "Win+E ve Explorer'ın kendi pencereleri Explorer'da kalır.",
                    "Ayarlardan kapatınca önceki durum tamamen geri yüklenir.",
                ] {
                    ui.label(egui::RichText::new(format!("• {t}")).color(crate::theme::TXT_DIM()));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    for (label, yes) in [("Etkinleştir", true), ("Vazgeç", false)] {
                        let r = ui.button(label);
                        crate::testkit::hot(format!("dlg:{label}"), r.rect, true);
                        if r.clicked() {
                            choice = Some(yes);
                        }
                    }
                });
            });
            if let Some(yes) = choice {
                self.confirm_integ = false;
                if yes {
                    let exe = std::env::current_exe().unwrap_or_default();
                    match crate::integration::enable(&crate::integration::Root::live(), &exe) {
                        Ok(()) => self.say("Varsayılan klasör yöneticisi etkinleştirildi", false),
                        Err(e) => self.say(format!("Etkinleştirilemedi: {e}"), true),
                    }
                    self.integ = None;
                }
            }
        }
        if let Some(v) = &self.confirm_del {
            let mut choice = None;
            egui::Window::new("Silme onayı").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label(format!("{} öğe Geri Dönüşüm Kutusu'na gönderilecek.", v.len()));
                ui.label(egui::RichText::new("Kalıcı silme yapılmaz; öğeleri kutudan geri alabilirsiniz.").color(crate::theme::TXT_DIM()));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    for (label, yes) in [("Geri Dönüşüm Kutusu'na gönder", true), ("Vazgeç", false)] {
                        let r = ui.button(label);
                        crate::testkit::hot(format!("dlg:{label}"), r.rect, true);
                        if r.clicked() {
                            choice = Some(yes);
                        }
                    }
                });
            });
            if let Some(yes) = choice {
                let v = self.confirm_del.take().unwrap();
                if yes {
                    let dirs: Vec<PathBuf> = v.iter().filter_map(|p| p.parent().map(|x| x.to_path_buf())).collect();
                    match winapi::recycle(&v) {
                        Ok(()) => self.say(format!("{} öğe Geri Dönüşüm Kutusu'na gönderildi", v.len()), false),
                        Err(e) => self.say(format!("Silinmedi: {e}"), true),
                    }
                    self.refresh_dirs(ctx, &dirs, None);
                }
            }
        }
    }

    /// Verilen klasörleri gösteren tüm sekmeleri yeniler. `dirs[0]` hedef klasördür; yeni öğe orada seçilir.
    pub fn refresh_dirs(&mut self, ctx: &egui::Context, dirs: &[PathBuf], select: Option<String>) {
        for p in &mut self.panes {
            for t in &mut p.tabs {
                if let Loc::Path(l) = &t.loc
                    && dirs.contains(l)
                    && t.mode == Mode::Browse
                {
                    t.pending_select = select.clone().filter(|_| dirs.first() == Some(l));
                    t.reload(ctx);
                }
            }
        }
        for d in dirs {
            self.tree.children.remove(d);
            if self.tree.open.contains(d) {
                self.load_tree_children(ctx, d);
            }
        }
    }

    fn paste_into(&mut self, ctx: &egui::Context, dst: PathBuf) {
        // Önce Windows panosu (Explorer dahil), yoksa uygulama içi pano.
        let sys = winapi::clipboard_get_files();
        let src = match (sys, self.clipboard.clone()) {
            (Some((v, cut)), _) => Some((if cut { Kind::Move } else { Kind::Copy }, v)),
            (None, c) => c,
        };
        if let Some((k, v)) = src {
            self.start_job(ctx, k, v, dst);
        } else {
            self.say("Panoda dosya yok", true);
        }
    }

    pub fn apply(&mut self, ctx: &egui::Context, a: Action) {
        let f = self.focus.min(self.panes.len() - 1);
        match a {
            Action::Nav(p, loc) => {
                self.focus = p;
                self.tab_mut(p).go(ctx, loc, true);
            }
            Action::Back(p) => {
                let t = self.tab_mut(p);
                if let Some(l) = t.back.pop() {
                    t.fwd.push(t.loc.clone());
                    t.go(ctx, l, false);
                }
            }
            Action::Fwd(p) => {
                let t = self.tab_mut(p);
                if let Some(l) = t.fwd.pop() {
                    t.back.push(t.loc.clone());
                    t.go(ctx, l, false);
                }
            }
            Action::Up(p) => {
                let t = self.tab_mut(p);
                let up = match &t.loc {
                    Loc::Path(x) => Some(x.parent().map(|q| Loc::Path(q.to_path_buf())).unwrap_or(Loc::Computer)),
                    Loc::Computer => Some(Loc::Home),
                    Loc::Home => None,
                };
                if let Some(u) = up {
                    t.go(ctx, u, true);
                }
            }
            Action::Refresh(p) => {
                self.drives = sys::drives();
                self.tab_mut(p).reload(ctx);
            }
            Action::Open(p) => sys::open(&p),
            Action::NewTab(p, loc) => {
                let h = self.show_hidden;
                let pane = &mut self.panes[p];
                pane.tabs.push(Tab::new(ctx, loc, h));
                pane.active = pane.tabs.len() - 1;
            }
            Action::CloseTab(p, k) => {
                let pane = &mut self.panes[p];
                if pane.tabs.len() > 1 && k < pane.tabs.len() {
                    pane.tabs[k].cancel.store(true, Ordering::Relaxed);
                    pane.tabs.remove(k);
                    if k < pane.active {
                        pane.active -= 1;
                    }
                    pane.active = pane.active.min(pane.tabs.len() - 1);
                }
            }
            Action::Switch(p, k) => {
                self.focus = p;
                self.panes[p].active = k;
            }
            Action::DeepSearch(p) => self.tab_mut(p).deep_search(ctx),
            Action::ReBrowse(p) => {
                let t = self.tab_mut(p);
                let f = t.filter.clone();
                t.reload(ctx);
                t.filter = f;
                t.recompute_view();
            }
            Action::Sort(p, col) => {
                let t = self.tab_mut(p);
                let asc = if t.sort.0 == col { !t.sort.1 } else { true };
                t.apply_sort(ctx, col, asc);
            }
            Action::SetView(m) => self.tab_mut(f).view_mode = m,
            Action::Copy | Action::Cut => {
                let v = self.tab(f).sel_paths();
                if !v.is_empty() {
                    let k = if matches!(a, Action::Cut) { Kind::Move } else { Kind::Copy };
                    let ok = winapi::clipboard_set_files(&v, k == Kind::Move);
                    self.sys_clip = ok;
                    self.say(format!("{} öğe panoda ({})", v.len(), if k == Kind::Move { "kes" } else { "kopyala" }), false);
                    self.clipboard = Some((k, v));
                }
            }
            Action::Paste => {
                if let Some(d) = self.tab(f).path().map(|p| p.to_path_buf()) {
                    self.paste_into(ctx, d);
                }
            }
            Action::PasteInto(d) => self.paste_into(ctx, d),
            Action::StartRename => {
                let t = self.tab_mut(f);
                if t.sel.len() == 1 {
                    let n = t.sel.iter().next().cloned().unwrap();
                    if let Some(i) = t.entries.iter().position(|e| e.name == n) {
                        t.scroll_to = t.view_pos(i);
                    }
                    t.rename = Some(Rename { orig: n.clone(), buf: n, focused: false });
                }
            }
            Action::RenameCommit(p, old, new) => {
                let t = self.tab_mut(p);
                t.rename = None;
                if old != new
                    && let Some(dir) = t.path().map(|d| d.to_path_buf())
                {
                    match ops::rename(&dir.join(&old), &new) {
                        Ok(np) => {
                            let n = np.file_name().map(|x| x.to_string_lossy().into_owned());
                            self.refresh_dirs(ctx, &[dir], n);
                        }
                        Err(e) => self.say(format!("Yeniden adlandırılamadı: {e}"), true),
                    }
                }
            }
            Action::NewFolder => {
                if let Some(dir) = self.tab(f).path().map(|d| d.to_path_buf()) {
                    match ops::new_folder(&dir) {
                        Ok(p) => {
                            let n = p.file_name().map(|x| x.to_string_lossy().into_owned());
                            self.refresh_dirs(ctx, std::slice::from_ref(&dir), n);
                            self.tab_mut(f).pending_rename = true;
                        }
                        Err(e) => self.say(format!("Klasör oluşturulamadı: {e}"), true),
                    }
                }
            }
            Action::NewFile => {
                if let Some(dir) = self.tab(f).path().map(|d| d.to_path_buf()) {
                    match ops::new_text_file(&dir) {
                        Ok(p) => {
                            let n = p.file_name().map(|x| x.to_string_lossy().into_owned());
                            self.refresh_dirs(ctx, std::slice::from_ref(&dir), n);
                            self.tab_mut(f).pending_rename = true;
                        }
                        Err(e) => self.say(format!("Dosya oluşturulamadı: {e}"), true),
                    }
                }
            }
            Action::SelectAll => self.tab_mut(f).select_all(),
            Action::ToggleFav(p) => {
                if let Some(i) = self.favs.iter().position(|x| *x == p) {
                    self.favs.remove(i);
                } else {
                    self.favs.push(p);
                }
                config::save_favorites(&self.favs);
            }
            Action::CopyPath => {
                let v = self.tab(f).sel_paths();
                if !v.is_empty() {
                    ctx.copy_text(v.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"));
                    self.say("Yol panoya kopyalandı", false);
                }
            }
            Action::Drop(dst, ctrl, shift) => {
                crate::dnd::trace(format!("Action::Drop dst={} drag={}", dst.display(), self.drag.is_some()));
                if let Some((_, srcs)) = self.drag.take() {
                    let kind = drag_kind(&srcs, &dst, ctrl, shift);
                    if can_drop(&srcs, &dst, kind == Kind::Copy) {
                        self.start_job(ctx, kind, srcs, dst);
                    }
                }
            }
            Action::CopyToOther(kind) => {
                if self.dual {
                    let other = 1 - f.min(1);
                    if let Some(d) = self.tab(other).path().map(|p| p.to_path_buf()) {
                        let v = self.tab(f).sel_paths();
                        self.start_job(ctx, kind, v, d);
                    }
                }
            }
            Action::Delete => {
                let v = self.tab(f).sel_paths();
                if !v.is_empty() {
                    self.confirm_del = Some(v);
                }
            }
            Action::Properties => {
                if let Some(p) = self.tab(f).sel_paths().first() {
                    winapi::shell_properties(p);
                } else if let Some(p) = self.tab(f).path() {
                    winapi::shell_properties(p);
                }
            }
            Action::ToggleHidden => {
                self.show_hidden = !self.show_hidden;
                self.settings.show_hidden = self.show_hidden;
                self.settings.save();
                let h = self.show_hidden;
                for p in &mut self.panes {
                    for t in &mut p.tabs {
                        t.hidden = h;
                        t.reload(ctx);
                    }
                }
            }
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        // egui, Escape'te odağı kare başında bırakır; bu yüzden önceki karedeki durumu da say.
        let typing = ctx.egui_wants_keyboard_input() || self.was_typing;
        let f = self.focus.min(self.panes.len() - 1);
        let (events, mods) = ctx.input(|i| (i.events.clone(), i.modifiers));
        for e in events {
            if typing {
                break;
            }
            match e {
                egui::Event::Copy => self.actions.push(Action::Copy),
                egui::Event::Cut => self.actions.push(Action::Cut),
                egui::Event::Paste(_) => self.actions.push(Action::Paste),
                _ => {}
            }
        }
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if mods.command && pressed(Key::T) {
            let l = self.tab(f).loc.clone();
            self.actions.push(Action::NewTab(f, l));
        }
        if mods.command && pressed(Key::W) {
            let a = self.panes[f].active;
            self.actions.push(Action::CloseTab(f, a));
        }
        if mods.alt && pressed(Key::ArrowLeft) {
            self.actions.push(Action::Back(f));
        }
        if mods.alt && pressed(Key::ArrowRight) {
            self.actions.push(Action::Fwd(f));
        }
        if mods.alt && pressed(Key::ArrowUp) {
            self.actions.push(Action::Up(f));
        }
        if pressed(Key::F5) {
            self.actions.push(Action::Refresh(f));
        }
        if pressed(Key::F3) {
            self.preview_open = !self.preview_open;
        }
        if mods.command && pressed(Key::L) {
            let t = self.tab_mut(f);
            t.editing = true;
            t.addr_focus = true;
        }
        if mods.command && pressed(Key::F) {
            self.focus_search = true;
        }
        if typing {
            return;
        }
        if mods.command && !mods.shift && pressed(Key::A) {
            self.actions.push(Action::SelectAll);
        }
        if mods.command && mods.shift && pressed(Key::N) {
            self.actions.push(Action::NewFolder);
        }
        if pressed(Key::Delete) {
            self.actions.push(Action::Delete);
        }
        if pressed(Key::F2) {
            self.actions.push(Action::StartRename);
        }
        if pressed(Key::Backspace) {
            self.actions.push(Action::Up(f));
        }
        if pressed(Key::Escape) {
            self.drag = None;
            self.tab_mut(f).sel.clear();
        }
        if pressed(Key::Enter) && !mods.alt {
            let t = self.tab(f);
            if let Some(c) = t.cursor.filter(|c| t.sel.len() == 1 && *c < t.entries.len())
                && let Some(root) = t.path()
            {
                let e = &t.entries[c];
                let p = root.join(&e.name);
                let a = if e.dir { Action::Nav(f, Loc::Path(p)) } else { Action::Open(p) };
                self.actions.push(a);
            }
        }
        let t = self.tab_mut(f);
        if t.path().is_some() {
            let cols = t.cols.max(1) as isize;
            let grid = t.view_mode != ViewMode::Details;
            let (mut dy, mut dx) = (0isize, 0isize);
            ctx.input(|i| {
                if i.key_pressed(Key::ArrowDown) {
                    dy += 1;
                }
                if i.key_pressed(Key::ArrowUp) {
                    dy -= 1;
                }
                if grid && i.key_pressed(Key::ArrowRight) {
                    dx += 1;
                }
                if grid && i.key_pressed(Key::ArrowLeft) {
                    dx -= 1;
                }
            });
            let delta = dx + dy * if grid { cols } else { 1 };
            if delta != 0 {
                t.move_cursor(delta, mods.shift);
            }
            if pressed(Key::Home) {
                t.cursor = None;
                t.move_cursor(0, mods.shift);
            }
            if pressed(Key::End) {
                t.move_cursor(isize::MAX / 2, mods.shift);
            }
        }
    }

    fn probe_step(&mut self, ctx: &egui::Context) {
        self.probe_scroll = None;
        let Some(mut p) = self.probe.take() else { return };
        ctx.request_repaint();
        let f = self.focus;
        match p.phase {
            0 => {
                p.first_frame_ms = p.start.elapsed().as_secs_f64() * 1000.0;
                let d = p.dir.clone();
                self.tab_mut(f).go(ctx, Loc::Path(d), false);
                p.phase = 1;
            }
            1 if {
                let t = self.tab(f);
                !t.loading && t.final_ms.is_some()
            } =>
            {
                let t = self.tab_mut(f);
                p.load = (t.first_rows_ms.unwrap_or(0.0), t.final_ms.unwrap_or(0.0));
                p.entries = t.entries.len();
                t.apply_sort_now(SortCol::Size, false);
                p.sort_ms.0 = t.sort_ms.unwrap_or(0.0);
                t.apply_sort_now(SortCol::Date, true);
                p.sort_ms.1 = t.sort_ms.unwrap_or(0.0);
                t.apply_sort_now(SortCol::Name, true);
                p.sort_ms.2 = t.sort_ms.unwrap_or(0.0);
                p.scroll_n = 0;
                p.phase = 2;
            }
            2 => {
                if p.scroll_n >= 300 {
                    let t = self.tab_mut(f);
                    t.filter = "9".into();
                    t.recompute_view();
                    p.filter_us = t.filter_us.unwrap_or(0);
                    p.phase = 3;
                    p.scroll_n = 0;
                } else {
                    p.scroll_n += 1;
                    self.probe_scroll = Some(p.scroll_n as f32 * 97.0);
                }
            }
            3 => {
                p.scroll_n += 1;
                if p.scroll_n > 5 {
                    let m = sys::mem_mb();
                    let s = format!(
                        "entries={}\nfirst_frame_ms={:.1}\nfirst_rows_ms={:.1}\nfull_listing_sorted_ms={:.1}\nsort_size_desc_ms={:.1}\nsort_date_asc_ms={:.1}\nsort_name_asc_ms={:.1}\nscroll_cpu_frame_avg_ms={:.3}\nscroll_cpu_frame_max_ms={:.3}\nfilter_recompute_us={}\nworking_set_mb={:.1}\npeak_working_set_mb={:.1}\n",
                        p.entries, p.first_frame_ms, p.load.0, p.load.1, p.sort_ms.0, p.sort_ms.1, p.sort_ms.2, p.scroll_sum / 300.0, p.scroll_max, p.filter_us, m.0, m.1
                    );
                    let _ = std::fs::write(&p.out, s);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            _ => {}
        }
        self.probe = Some(p);
    }

    fn sync_panes(&mut self, ctx: &egui::Context) {
        if self.dual && self.panes.len() < 2 {
            let (h, loc) = (self.show_hidden, self.tab(0).loc.clone());
            self.panes.push(Pane { tabs: vec![Tab::new(ctx, loc, h)], active: 0 });
        }
        if !self.dual && self.panes.len() > 1 {
            self.panes.truncate(1);
            self.focus = 0;
        }
    }
}

impl App {
    /// Test düzeneği için durum görüntüsü.
    pub fn state(&self) -> std::collections::BTreeMap<String, String> {
        let f = self.focus.min(self.panes.len() - 1);
        let t = self.tab(f);
        let mut m = std::collections::BTreeMap::new();
        let mut sel: Vec<_> = t.sel.iter().cloned().collect();
        sel.sort();
        m.insert("loc".into(), match &t.loc {
            Loc::Home => "home".into(),
            Loc::Computer => "computer".into(),
            Loc::Path(p) => p.display().to_string(),
        });
        m.insert("count".into(), t.count().to_string());
        m.insert("total".into(), t.entries.len().to_string());
        m.insert("sel".into(), sel.join("|"));
        m.insert("nsel".into(), sel.len().to_string());
        m.insert("view".into(), match t.view_mode { ViewMode::Details => "details", ViewMode::List => "list", ViewMode::Icons => "icons" }.into());
        m.insert("dual".into(), self.dual.to_string());
        m.insert("preview".into(), self.preview_open.to_string());
        m.insert("sidebar".into(), self.sidebar_open.to_string());
        m.insert("hidden".into(), self.show_hidden.to_string());
        m.insert("tabs".into(), self.panes[f].tabs.len().to_string());
        m.insert("activetab".into(), self.panes[f].active.to_string());
        m.insert("focus".into(), f.to_string());
        m.insert("clipboard".into(), match &self.clipboard {
            None => "none".into(),
            Some((k, v)) => format!("{}:{}", if *k == Kind::Move { "cut" } else { "copy" }, v.len()),
        });
        m.insert("integ".into(), format!("{:?}", crate::integration::status(&crate::integration::Root::live(), &std::env::current_exe().unwrap_or_default())));
        m.insert("toast".into(), self.toast.as_ref().map(|t| t.0.clone()).unwrap_or_default());
        m.insert("job".into(), self.job.as_ref().map(|j| j.label.clone()).unwrap_or_else(|| "none".into()));
        m.insert("dialog".into(), if self.pending.is_some() { "conflict".into() } else if self.confirm_del.is_some() { "delete".into() } else if self.confirm_integ { "integration".into() } else if self.legacy_integ { "migrate".into() } else { "none".into() });
        m.insert("sort".into(), format!("{:?}:{}", t.sort.0, if t.sort.1 { "asc" } else { "desc" }).to_lowercase());
        m.insert("rename".into(), t.rename.as_ref().map(|r| r.orig.clone()).unwrap_or_default());
        m.insert("editing".into(), t.editing.to_string());
        m.insert("filter".into(), t.filter.clone());
        m.insert("mode".into(), if t.mode == Mode::Search { "search" } else { "browse" }.into());
        m.insert("back".into(), t.back.len().to_string());
        m.insert("fwd".into(), t.fwd.len().to_string());
        m.insert("loading".into(), t.loading.to_string());
        m.insert("favs".into(), self.favs.len().to_string());
        m.insert("lastopen".into(), sys::LAST_OPEN.lock().unwrap().as_ref().map(|p| p.display().to_string()).unwrap_or_default());
        m.insert("theme".into(), format!("{:?}/{}", self.settings.theme, if crate::theme::is_light() { "light" } else { "dark" }).to_lowercase());
        m.insert("iconscale".into(), self.settings.icon_scale.to_string());
        m.insert("hiderecents".into(), self.settings.hide_recents.to_string());
        m.insert("settings".into(), self.settings_open.to_string());
        m.insert("extreloads".into(), self.ext_reloads.to_string());
        m.insert("treeopen".into(), self.tree.open.len().to_string());
        m
    }
}

impl eframe::App for App {
    #[cfg(feature = "testkit")]
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(mut k) = self.kit.take() {
            let st = self.state();
            k.drive(ctx, raw, &st);
            self.kit = Some(k);
        }
    }

    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        let t0 = Instant::now();
        self.sync_panes(&ctx);
        self.poll_background(&ctx);
        self.probe_step(&ctx);
        self.sync_preview(&ctx);
        self.mem = sys::mem_mb();
        self.drop_target = None;
        if !self.dnd_ready {
            self.dnd_ready = crate::dnd::install(&ctx);
            if !self.dnd_ready {
                ctx.request_repaint_after(std::time::Duration::from_millis(100)); // pencere henüz görünür değil: tekrar dene
            }
        }
        // Başka uygulamadan gelen sürükleme: imleç konumu/Ctrl/Shift OLE'den gelir, hedefler aynı kodla bulunur.
        let (ext, dropped) = crate::dnd::frame(ctx.pixels_per_point());
        if let Some(d) = dropped {
            crate::dnd::set_hover(Some((egui::pos2(d.pos.0, d.pos.1), d.ctrl, d.shift)));
            self.drag = Some((EXT, d.paths.clone()));
            self.ext_drop = Some(d);
        } else if let Some(f) = ext {
            crate::dnd::set_hover(Some((egui::pos2(f.pos.0, f.pos.1), f.ctrl, f.shift)));
            if !matches!(self.drag, Some((EXT, _))) {
                self.drag = Some((EXT, f.paths));
            }
        } else {
            crate::dnd::set_hover(None);
            if matches!(self.drag, Some((EXT, _))) {
                self.drag = None;
            }
        }
        #[cfg(feature = "testkit")]
        if let Some(n) = ctx.input(|i| (!i.raw.dropped_files.is_empty()).then_some(i.raw.dropped_files.len())) {
            crate::dnd::trace(format!("winit dropped_files n={n}"));
        }
        #[cfg(feature = "testkit")]
        ctx.input(|i| {
            if i.pointer.any_pressed() {
                crate::dnd::trace(format!("press pos={:?} focused={}", i.pointer.interact_pos(), i.focused));
            }
            if i.pointer.any_released() {
                crate::dnd::trace(format!("release_evt pos={:?}", i.pointer.interact_pos()));
            }
        });
        self.handle_keys(&ctx);

        // Büyütülmüş çerçevesiz pencere her kenardan ~8 px taşar; içeriği iş alanına sığdır.
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            let pad = 8.0 / ctx.pixels_per_point();
            let fr = || egui::Frame::NONE.fill(crate::theme::PANEL());
            egui::Panel::top("maxpad_t").exact_size(pad).frame(fr()).show_separator_line(false).show(root, |_| {});
            egui::Panel::bottom("maxpad_b").exact_size(pad).frame(fr()).show_separator_line(false).show(root, |_| {});
            egui::Panel::left("maxpad_l").exact_size(pad).frame(fr()).show_separator_line(false).show(root, |_| {});
            egui::Panel::right("maxpad_r").exact_size(pad).frame(fr()).show_separator_line(false).show(root, |_| {});
        }
        self.toolbar(root, &ctx);
        self.global_status(root);
        self.sync_panes(&ctx); // araç çubuğu çift paneli bu karede değiştirmiş olabilir
        if self.sidebar_open {
            self.sidebar(root, &ctx);
        }
        if self.preview_open {
            self.preview_panel(root, &ctx);
        }
        if self.dual {
            let half = (root.available_width() * 0.5).max(260.0);
            egui::Panel::right("pane1")
                .default_size(half)
                .size_range(220.0..=4000.0)
                .resizable(true)
                .frame(egui::Frame::NONE.fill(crate::theme::PANEL()))
                .show(root, |ui| self.pane_ui(ui, &ctx, 1));
        }
        egui::CentralPanel::no_frame().show(root, |ui| self.pane_ui(ui, &ctx, 0));

        self.dialogs(&ctx);
        if !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            self.edge_resize(&ctx);
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::NULL.with("winborder"))).rect_stroke(ctx.content_rect(), 0.0, egui::Stroke::new(1.0, crate::theme::BORDER()), egui::StrokeKind::Inside);
        }
        self.settings_window(&ctx);
        self.was_typing = ctx.egui_wants_keyboard_input();
        self.drag_overlay(&ctx);
        let internal = self.drag.as_ref().is_some_and(|(p, _)| *p != EXT);
        if let Some((EXT, v)) = &self.drag {
            let (c, s) = crate::dnd::mods(&ctx);
            crate::dnd::set_effect(match &self.drop_target {
                Some(t) if drag_kind(v, t, c, s) == Kind::Copy => crate::dnd::COPY,
                Some(_) => crate::dnd::MOVE,
                None => crate::dnd::NONE,
            });
        }
        if let Some(d) = self.ext_drop.take() {
            crate::dnd::trace(format!("ext_drop pos={:?} target={:?}", d.pos, self.drop_target));
            crate::dnd::set_hover(None);
            match self.drop_target.take() {
                Some(t) => self.actions.push(Action::Drop(t, d.ctrl, d.shift)),
                None => self.drag = None,
            }
        } else if internal && ctx.input(|i| i.pointer.any_released()) {
            let (ctrl, shift) = crate::dnd::mods(&ctx);
            crate::dnd::trace(format!("release target={:?}", self.drop_target));
            match self.drop_target.take() {
                Some(t) => self.actions.push(Action::Drop(t, ctrl, shift)),
                None => self.drag = None,
            }
        } else if internal {
            // İmleç pencereden çıktıysa dosyalar OLE ile diğer uygulamalara sürüklenir.
            let screen = ctx.content_rect(); // ctx.input içinde ctx çağrısı kilitlenir
            let out = ctx.input(|i| i.pointer.hover_pos().is_none() || i.pointer.latest_pos().is_some_and(|p| !screen.contains(p))) || crate::dnd::cursor_over_other_window();
            if out && ctx.input(|i| i.pointer.primary_down()) && crate::dnd::left_button_down() {
                if let Some((_, paths)) = self.drag.take() {
                    crate::dnd::trace(format!("drag_out n={}", paths.len()));
                    let dirs: Vec<PathBuf> = paths.iter().filter_map(|p| p.parent().map(|d| d.to_path_buf())).collect();
                    let eff = crate::dnd::drag_out(&paths);
                    crate::dnd::trace(format!("drag_out result={eff:?}"));
                    crate::dnd::release_mouse();
                    self.refresh_dirs(&ctx, &dirs, None);
                    self.say(
                        match eff {
                            Some(crate::dnd::COPY) => "Dosyalar başka uygulamaya kopyalandı",
                            Some(crate::dnd::MOVE) => "Dosyalar başka uygulamaya taşındı",
                            _ => "Sürükleme iptal edildi veya bırakılamadı; dosyalar yerinde",
                        },
                        false,
                    );
                }
            } else if let Some((_, v)) = &self.drag {
                let (c, s) = crate::dnd::mods(&ctx);
                ctx.set_cursor_icon(match &self.drop_target {
                    Some(t) if drag_kind(v, t, c, s) == Kind::Copy => egui::CursorIcon::Copy,
                    Some(_) => egui::CursorIcon::Grabbing,
                    None => egui::CursorIcon::NoDrop,
                });
            }
        }
        for a in std::mem::take(&mut self.actions) {
            self.apply(&ctx, a);
        }
        #[cfg(feature = "testkit")]
        crate::testkit::dump_hot(&ctx);
        self.frame_ms = self.frame_ms * 0.9 + t0.elapsed().as_secs_f64() * 100.0;
        if let Some(p) = self.probe.as_mut().filter(|p| p.phase == 2) {
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            p.scroll_sum += ms;
            p.scroll_max = p.scroll_max.max(ms);
        }
    }
}

#[cfg(test)]
mod dnd_tests {
    use super::*;

    fn tmp(n: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("nox_dnd_{n}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn kind_follows_modifiers_then_volume() {
        let (a, b) = (PathBuf::from(r"C:\x\a.txt"), PathBuf::from(r"D:\y"));
        let same = PathBuf::from(r"C:\z");
        assert_eq!(drag_kind(std::slice::from_ref(&a), &same, false, false), Kind::Move, "aynı sürücü: taşı");
        assert_eq!(drag_kind(std::slice::from_ref(&a), &b, false, false), Kind::Copy, "farklı sürücü: kopyala");
        assert_eq!(drag_kind(std::slice::from_ref(&a), &same, true, false), Kind::Copy, "Ctrl: kopyala");
        assert_eq!(drag_kind(std::slice::from_ref(&a), &b, false, true), Kind::Move, "Shift: taşı");
        assert_eq!(drag_kind(std::slice::from_ref(&a), &b, true, true), Kind::Copy, "Ctrl, Shift'e baskın");
    }

    #[test]
    fn drop_rules_reject_self_descendant_and_noop_move() {
        let d = tmp("rules");
        let (up, alt) = (d.join("Ust"), d.join("Ust").join("Alt"));
        std::fs::create_dir_all(&alt).unwrap();
        let f = d.join("a.txt");
        std::fs::write(&f, b"x").unwrap();
        assert!(!can_drop(std::slice::from_ref(&up), &up, true), "klasör kendi üzerine");
        assert!(!can_drop(std::slice::from_ref(&up), &alt, true), "klasör kendi altına");
        assert!(!can_drop(std::slice::from_ref(&f), &d, false), "aynı klasöre taşıma anlamsız");
        assert!(can_drop(std::slice::from_ref(&f), &d, true), "aynı klasöre Ctrl ile kopya serbest");
        assert!(can_drop(std::slice::from_ref(&f), &up, false));
        assert!(!can_drop(&[], &d, true));
        let _ = std::fs::remove_dir_all(d);
    }
}
