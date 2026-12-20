//! Windows OLE sürükle-bırak.
//! Dışarı: seçili dosyalar kabuk veri nesnesiyle (CF_HDROP dahil) `DoDragDrop`'a verilir; Explorer, tarayıcılar ve diğer
//! uygulamalar bırakabilir. İçeri: winit'in her zaman "kopyala" diyen hedefi yerine kendi `IDropTarget`'ımız kayıtlıdır;
//! Ctrl/Shift ve hedef klasöre göre doğru etkiyi (kopyala/taşı/yok) bildirir. Hiçbir dosya burada silinmez veya taşınmaz.
use eframe::egui;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, POINT, POINTL};
use windows_sys::Win32::System::Com::{FORMATETC, STGMEDIUM};
use windows_sys::Win32::System::Ole::{DoDragDrop, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop};
use windows_sys::Win32::UI::Shell::Common::ITEMIDLIST;
use windows_sys::Win32::UI::Shell::{DragQueryFileW, ILClone, ILFindLastID, ILFree, ILRemoveLastID, SHCreateDataObject, SHParseDisplayName};
use windows_sys::core::GUID;

type HResult = i32;
pub const NONE: u32 = 0;
pub const COPY: u32 = 1;
pub const MOVE: u32 = 2;
const MK_SHIFT: u32 = 4;
const MK_CONTROL: u32 = 8;
const MK_LBUTTON: u32 = 1;
const CF_HDROP: u16 = 15;
const E_NOINTERFACE: HResult = 0x8000_4002u32 as i32;
const DRAGDROP_S_DROP: HResult = 0x0004_0100;
const DRAGDROP_S_CANCEL: HResult = 0x0004_0101;
const DRAGDROP_S_USEDEFAULTCURSORS: HResult = 0x0004_0102;
const IID_IUNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
const IID_IDROPTARGET: GUID = GUID::from_u128(0x00000122_0000_0000_c000_000000000046);
const IID_IDROPSOURCE: GUID = GUID::from_u128(0x00000121_0000_0000_c000_000000000046);
const IID_IDATAOBJECT: GUID = GUID::from_u128(0x0000010e_0000_0000_c000_000000000046);

/// Yalnızca test derlemesinde: `FE_DND_LOG` dosyasına OLE olaylarını yazar.
#[cfg(feature = "testkit")]
pub fn trace(m: String) {
    if let Some(p) = std::env::var_os("FE_DND_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let _ = writeln!(f, "{m}");
        }
    }
}
#[cfg(not(feature = "testkit"))]
pub fn trace(_: String) {}

fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

/// Başka bir uygulamadan (veya dışarı çıkıp geri dönen kendi sürüklememizden) gelen bırakma isteği.
pub struct Dropped {
    pub paths: Vec<PathBuf>,
    pub pos: (f32, f32),
    pub ctrl: bool,
    pub shift: bool,
}

#[derive(Default)]
struct St {
    ctx: Option<egui::Context>,
    hwnd: usize,
    ppp: f32,
    active: bool,
    paths: Vec<PathBuf>,
    pos: (f32, f32),
    keys: u32,
    allowed: u32,
    /// Arayüzün son karede hesapladığı etki (hedef yok = NONE).
    effect: u32,
    dropped: Option<Dropped>,
}

static ST: Mutex<St> = Mutex::new(St { ctx: None, hwnd: 0, ppp: 1.0, active: false, paths: vec![], pos: (0.0, 0.0), keys: 0, allowed: 0, effect: 0, dropped: None });

fn st() -> std::sync::MutexGuard<'static, St> {
    ST.lock().unwrap_or_else(|e| e.into_inner())
}

/// Her karenin başında: dışarıdan sürükleme sürüyorsa (yollar, imleç konumu, Ctrl, Shift).
pub struct Frame {
    pub paths: Vec<PathBuf>,
    pub pos: (f32, f32),
    pub ctrl: bool,
    pub shift: bool,
}

pub fn frame(ppp: f32) -> (Option<Frame>, Option<Dropped>) {
    let mut s = st();
    s.ppp = ppp;
    let f = s.active.then(|| Frame { paths: s.paths.clone(), pos: s.pos, ctrl: s.keys & MK_CONTROL != 0, shift: s.keys & MK_SHIFT != 0 });
    (f, s.dropped.take())
}

/// Arayüzün hesapladığı etki (COPY/MOVE/NONE); sonraki DragOver/Drop bunu bildirir.
pub fn set_effect(e: u32) {
    st().effect = e;
}

thread_local! {
    static HOVER: std::cell::Cell<Option<(egui::Pos2, bool, bool)>> = const { std::cell::Cell::new(None) };
}

/// Dışarıdan sürükleme sırasında egui imleç olayı almaz; konum ve değiştiriciler buradan okunur.
pub fn set_hover(h: Option<(egui::Pos2, bool, bool)>) {
    HOVER.with(|c| c.set(h));
}

pub fn hover(ctx: &egui::Context) -> Option<egui::Pos2> {
    HOVER.with(|c| c.get()).map(|h| h.0).or_else(|| ctx.input(|i| i.pointer.hover_pos()))
}

/// (Ctrl, Shift)
pub fn mods(ctx: &egui::Context) -> (bool, bool) {
    HOVER.with(|c| c.get()).map(|h| (h.1, h.2)).unwrap_or_else(|| ctx.input(|i| (i.modifiers.command, i.modifiers.shift)))
}

// ───────────── IDropTarget ─────────────

#[repr(C)]
struct TargetVtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HResult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    drag_enter: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, POINTL, *mut u32) -> HResult,
    drag_over: unsafe extern "system" fn(*mut c_void, u32, POINTL, *mut u32) -> HResult,
    drag_leave: unsafe extern "system" fn(*mut c_void) -> HResult,
    drop: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, POINTL, *mut u32) -> HResult,
}

#[repr(C)]
struct Obj<V>(*const V);
unsafe impl<V> Sync for Obj<V> {}

static TARGET_VT: TargetVtbl = TargetVtbl { qi: t_qi, add_ref, release, drag_enter: t_enter, drag_over: t_over, drag_leave: t_leave, drop: t_drop };
static TARGET: Obj<TargetVtbl> = Obj(&TARGET_VT);

unsafe extern "system" fn t_qi(this: *mut c_void, riid: *const GUID, out: *mut *mut c_void) -> HResult {
    unsafe {
        trace(format!("qi {:08x}-{:04x}-{:04x}", (*riid).data1, (*riid).data2, (*riid).data3));
        if guid_eq(&*riid, &IID_IUNKNOWN) || guid_eq(&*riid, &IID_IDROPTARGET) {
            *out = this;
            0
        } else {
            *out = std::ptr::null_mut();
            E_NOINTERFACE
        }
    }
}
unsafe extern "system" fn add_ref(_: *mut c_void) -> u32 {
    1
}
unsafe extern "system" fn release(_: *mut c_void) -> u32 {
    1
}

fn client_pos(s: &St, pt: POINTL) -> (f32, f32) {
    let mut p = POINT { x: pt.x, y: pt.y };
    unsafe { windows_sys::Win32::Graphics::Gdi::ScreenToClient(s.hwnd as HWND, &mut p) };
    (p.x as f32 / s.ppp.max(0.5), p.y as f32 / s.ppp.max(0.5))
}

/// İstenen etkiyi kaynağın izin verdiği etkilere sığdırır.
fn fit(want: u32, allowed: u32) -> u32 {
    if want & allowed != 0 {
        want & allowed
    } else if want != NONE && allowed & COPY != 0 {
        COPY
    } else if want != NONE && allowed & MOVE != 0 {
        MOVE
    } else {
        NONE
    }
}

unsafe extern "system" fn t_enter(_: *mut c_void, data: *mut c_void, keys: u32, pt: POINTL, effect: *mut u32) -> HResult {
    unsafe {
        let allowed = *effect;
        trace(format!("enter0 data={data:?}"));
        let (paths, has) = read_hdrop(data);
        trace(format!("enter has={has} n={} keys={keys} allowed={allowed}", paths.len()));
        let mut s = st();
        s.paths = paths;
        s.keys = keys;
        s.allowed = allowed;
        s.pos = client_pos(&s, pt);
        s.active = has;
        s.effect = if has { COPY } else { NONE };
        *effect = if has { fit(COPY, allowed) } else { NONE };
        if let Some(c) = &s.ctx {
            c.request_repaint();
        }
        0
    }
}
unsafe extern "system" fn t_over(_: *mut c_void, keys: u32, pt: POINTL, effect: *mut u32) -> HResult {
    unsafe {
        trace(format!("over keys={keys}"));
        let mut s = st();
        s.keys = keys;
        s.allowed = *effect;
        s.pos = client_pos(&s, pt);
        *effect = if s.active { fit(s.effect, s.allowed) } else { NONE };
        if let Some(c) = &s.ctx {
            c.request_repaint();
        }
        0
    }
}
unsafe extern "system" fn t_leave(_: *mut c_void) -> HResult {
    let mut s = st();
    s.active = false;
    s.paths.clear();
    if let Some(c) = &s.ctx {
        c.request_repaint();
    }
    0
}
unsafe extern "system" fn t_drop(_: *mut c_void, data: *mut c_void, keys: u32, pt: POINTL, effect: *mut u32) -> HResult {
    unsafe {
        let (mut paths, _) = read_hdrop(data);
        let mut s = st();
        if paths.is_empty() {
            paths = std::mem::take(&mut s.paths);
        }
        s.keys = keys;
        let pos = client_pos(&s, pt);
        let eff = fit(s.effect, *effect);
        trace(format!("drop n={} want={} allowed={} -> {eff} keys={keys}", paths.len(), s.effect, *effect));
        s.active = false;
        s.paths.clear();
        if eff == NONE || paths.is_empty() {
            *effect = NONE;
        } else {
            s.dropped = Some(Dropped { paths, pos, ctrl: keys & MK_CONTROL != 0, shift: keys & MK_SHIFT != 0 });
            // Taşıma işlemini biz yaparız ("optimized move"): kaynağın dosyaları ayrıca silmemesi için NONE bildiririz.
            *effect = if eff == MOVE { NONE } else { eff };
        }
        if let Some(c) = &s.ctx {
            c.request_repaint();
        }
        0
    }
}

#[repr(C)]
struct DataObjVtbl {
    qi: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_data: unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut STGMEDIUM) -> HResult,
    get_data_here: usize,
    query_get_data: unsafe extern "system" fn(*mut c_void, *const FORMATETC) -> HResult,
}

/// IDataObject'ten CF_HDROP yollarını okur. İkinci değer: biçim sunuluyor mu.
unsafe fn read_hdrop(obj: *mut c_void) -> (Vec<PathBuf>, bool) {
    unsafe {
        if obj.is_null() {
            return (vec![], false);
        }
        let vt = *(obj as *const *const DataObjVtbl);
        let fmt = FORMATETC { cfFormat: CF_HDROP, ptd: std::ptr::null_mut(), dwAspect: 1, lindex: -1, tymed: 1 };
        let has = ((*vt).query_get_data)(obj, &fmt) == 0;
        let mut med: STGMEDIUM = std::mem::zeroed();
        if !has || ((*vt).get_data)(obj, &fmt, &mut med) != 0 {
            return (vec![], has);
        }
        let h = med.u.hGlobal;
        let n = DragQueryFileW(h, u32::MAX, std::ptr::null_mut(), 0);
        let mut out = vec![];
        for i in 0..n {
            let len = DragQueryFileW(h, i, std::ptr::null_mut(), 0) as usize;
            let mut buf = vec![0u16; len + 1];
            DragQueryFileW(h, i, buf.as_mut_ptr(), buf.len() as u32);
            buf.truncate(len);
            out.push(PathBuf::from(<std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(&buf)));
        }
        ReleaseStgMedium(&mut med);
        (out, true)
    }
}

/// Bu pencerenin üst düzey tutamacı: çağıran iş parçacığındaki, başlığı "NoxPath" olan görünür pencere.
fn find_window() -> Option<HWND> {
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, GetWindowTextW, IsWindowVisible};
    unsafe extern "system" fn cb(h: HWND, l: isize) -> i32 {
        unsafe {
            let mut buf = [0u16; 16];
            let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) as usize;
            if IsWindowVisible(h) != 0 && String::from_utf16_lossy(&buf[..n]) == "NoxPath" {
                *(l as *mut HWND) = h;
                return 0;
            }
        }
        1
    }
    let mut found: HWND = std::ptr::null_mut();
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(cb), &mut found as *mut HWND as isize) };
    (!found.is_null()).then_some(found)
}

/// winit'in "her zaman kopyala" hedefinin yerine kendi hedefimizi kaydeder. Pencere hazır değilse false (sonra yeniden denenir).
pub fn install(ctx: &egui::Context) -> bool {
    let Some(hwnd) = find_window() else { return false };
    #[cfg(feature = "testkit")]
    if std::env::var_os("FE_DND_SKIP").is_some() {
        return true;
    }
    unsafe {
        let rv = RevokeDragDrop(hwnd);
        let hr = RegisterDragDrop(hwnd, &TARGET as *const _ as *mut c_void);
        trace(format!("install hwnd={hwnd:?} revoke={rv:#x} register={hr:#x} target={:p}", &TARGET));
        let mut s = st();
        s.ctx = Some(ctx.clone());
        s.hwnd = hwnd as usize;
        hr == 0
    }
}

// ───────────── IDropSource + dışarı sürükleme ─────────────

#[repr(C)]
struct SourceVtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HResult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    query_continue: unsafe extern "system" fn(*mut c_void, i32, u32) -> HResult,
    give_feedback: unsafe extern "system" fn(*mut c_void, u32) -> HResult,
}
static SOURCE_VT: SourceVtbl = SourceVtbl { qi: s_qi, add_ref, release, query_continue: s_continue, give_feedback: s_feedback };
static SOURCE: Obj<SourceVtbl> = Obj(&SOURCE_VT);

unsafe extern "system" fn s_qi(this: *mut c_void, riid: *const GUID, out: *mut *mut c_void) -> HResult {
    unsafe {
        if guid_eq(&*riid, &IID_IUNKNOWN) || guid_eq(&*riid, &IID_IDROPSOURCE) {
            *out = this;
            0
        } else {
            *out = std::ptr::null_mut();
            E_NOINTERFACE
        }
    }
}
unsafe extern "system" fn s_continue(_: *mut c_void, escape: i32, keys: u32) -> HResult {
    if escape != 0 {
        DRAGDROP_S_CANCEL
    } else if keys & MK_LBUTTON == 0 {
        DRAGDROP_S_DROP
    } else {
        0
    }
}
unsafe extern "system" fn s_feedback(_: *mut c_void, _: u32) -> HResult {
    DRAGDROP_S_USEDEFAULTCURSORS // sistemin kopyala/taşı/yasak imleçleri
}

fn wide(p: &std::path::Path) -> Vec<u16> {
    std::os::windows::ffi::OsStrExt::encode_wide(p.as_os_str()).chain(Some(0)).collect()
}

/// Dosyaları başka uygulamalara sürükler (fare tuşu basılıyken çağrılır; bırakılana ya da Esc'ye kadar bloklar).
/// Dönüş: hedefin bildirdiği etki. Dosyalara hiç dokunulmaz; MOVE'da hedef kendi işini yapmıştır.
pub fn drag_out(paths: &[PathBuf]) -> Option<u32> {
    let first = paths.first()?;
    unsafe {
        let mut abs: Vec<*mut ITEMIDLIST> = vec![];
        for p in paths.iter().filter(|p| p.parent() == first.parent()) {
            let w = wide(p);
            let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
            if SHParseDisplayName(w.as_ptr(), std::ptr::null_mut(), &mut pidl, 0, std::ptr::null_mut()) == 0 && !pidl.is_null() {
                abs.push(pidl);
            }
        }
        let cleanup = |abs: &[*mut ITEMIDLIST]| abs.iter().for_each(|p| ILFree(*p));
        if abs.is_empty() {
            return None;
        }
        let parent = ILClone(abs[0]);
        ILRemoveLastID(parent);
        let kids: Vec<*const ITEMIDLIST> = abs.iter().map(|p| ILFindLastID(*p) as *const ITEMIDLIST).collect();
        let mut obj: *mut c_void = std::ptr::null_mut();
        let hr = SHCreateDataObject(parent, kids.len() as u32, kids.as_ptr(), std::ptr::null_mut(), &IID_IDATAOBJECT, &mut obj);
        ILFree(parent);
        cleanup(&abs);
        if hr != 0 || obj.is_null() {
            return None;
        }
        let mut effect = 0u32;
        let r = DoDragDrop(obj, &SOURCE as *const _ as *mut c_void, COPY | MOVE, &mut effect);
        let vt = *(obj as *const *const DataObjVtbl);
        ((*vt).release)(obj);
        trace(format!("DoDragDrop r={r:#x} effect={effect}"));
        Some(if r == DRAGDROP_S_DROP { effect } else { NONE })
    }
}

/// Sürükleme OLE döngüsünde bittiğinde egui fare bırakma olayını görmez; pencereye yapay bir WM_LBUTTONUP gönderilir.
pub fn release_mouse() {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, PostMessageW, WM_LBUTTONUP};
    let hwnd = st().hwnd as HWND;
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut p);
        PostMessageW(hwnd, WM_LBUTTONUP, 0, ((p.y as u16 as isize) << 16) | (p.x as u16 as isize));
    }
}

/// Sol fare tuşu gerçekten basılı mı (yapay test olaylarında değil)?
pub fn left_button_down() -> bool {
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) < 0 }
}

/// İmlecin altındaki üst düzey pencere bu pencere değil mi? (Başka bir pencere NoxPath'in üstüne binmişse imleç
/// NoxPath dikdörtgeninin içinde kalsa bile sürükleme o pencereye gidiyor demektir.)
pub fn cursor_over_other_window() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetCursorPos, WindowFromPoint};
    let me = st().hwnd;
    if me == 0 {
        return false;
    }
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut p) == 0 {
            return false;
        }
        let h = WindowFromPoint(p);
        !h.is_null() && GetAncestor(h, GA_ROOT) as usize != me
    }
}
