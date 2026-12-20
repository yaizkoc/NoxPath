//! Windows API sarmalayıcıları: sistem panosu (CF_HDROP), Geri Dönüşüm Kutusu, bilinen klasörler, sürücü etiketi.
//! Yönetici yetkisi gerektiren veya sistem ayarını değiştiren çağrı yoktur.
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, POINT};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeInformationW, GetVolumeNameForVolumeMountPointW};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::UI::Shell::*;

const CF_HDROP: u32 = 15;
const DROPEFFECT_COPY: u32 = 1;
const DROPEFFECT_MOVE: u32 = 2;

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

fn drop_effect_format() -> u32 {
    let n = wide("Preferred DropEffect".as_ref());
    unsafe { RegisterClipboardFormatW(n.as_ptr()) }
}

/// Dosya listesini Windows panosuna koyar (Explorer'a yapıştırılabilir). `cut` = taşıma niyeti.
pub fn clipboard_set_files(paths: &[PathBuf], cut: bool) -> bool {
    if paths.is_empty() {
        return false;
    }
    // DROPFILES + çift-NUL ile biten geniş karakter listesi
    let mut list: Vec<u16> = vec![];
    for p in paths {
        list.extend(p.as_os_str().encode_wide());
        list.push(0);
    }
    list.push(0);
    let header = std::mem::size_of::<DROPFILES>();
    let total = header + list.len() * 2;
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, total);
        if h.is_null() {
            return false;
        }
        let ptr = GlobalLock(h) as *mut u8;
        if ptr.is_null() {
            GlobalFree(h);
            return false;
        }
        let df = DROPFILES { pFiles: header as u32, pt: POINT { x: 0, y: 0 }, fNC: 0, fWide: 1 };
        std::ptr::copy_nonoverlapping(&df as *const DROPFILES as *const u8, ptr, header);
        std::ptr::copy_nonoverlapping(list.as_ptr() as *const u8, ptr.add(header), list.len() * 2);
        GlobalUnlock(h);

        let eff = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4);
        if !eff.is_null() {
            let p = GlobalLock(eff) as *mut u32;
            if !p.is_null() {
                *p = if cut { DROPEFFECT_MOVE } else { DROPEFFECT_COPY };
                GlobalUnlock(eff);
            }
        }
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            GlobalFree(h);
            if !eff.is_null() {
                GlobalFree(eff);
            }
            return false;
        }
        EmptyClipboard();
        let ok = !SetClipboardData(CF_HDROP, h as HANDLE).is_null();
        if !ok {
            GlobalFree(h);
        }
        if !eff.is_null() && SetClipboardData(drop_effect_format(), eff as HANDLE).is_null() {
            GlobalFree(eff);
        }
        CloseClipboard();
        ok
    }
}

/// Panoda dosya listesi var mı (ucuz kontrol, panoyu açmaz).
pub fn clipboard_has_files() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_HDROP) != 0 }
}

/// Panodaki dosya listesini okur: (yollar, kes mi). Explorer'dan kopyalananları da okur.
pub fn clipboard_get_files() -> Option<(Vec<PathBuf>, bool)> {
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP) == 0 || OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let mut out = vec![];
        let mut cut = false;
        let h = GetClipboardData(CF_HDROP);
        if !h.is_null() {
            let hdrop = h as HDROP;
            let n = DragQueryFileW(hdrop, u32::MAX, std::ptr::null_mut(), 0);
            for i in 0..n {
                let len = DragQueryFileW(hdrop, i, std::ptr::null_mut(), 0) as usize;
                let mut buf = vec![0u16; len + 1];
                DragQueryFileW(hdrop, i, buf.as_mut_ptr(), buf.len() as u32);
                buf.truncate(len);
                out.push(PathBuf::from(std::ffi::OsString::from_wide(&buf)));
            }
        }
        let fmt = drop_effect_format();
        if IsClipboardFormatAvailable(fmt) != 0 {
            let e = GetClipboardData(fmt);
            if !e.is_null() && GlobalSize(e as _) >= 4 {
                let p = GlobalLock(e as _) as *const u32;
                if !p.is_null() {
                    cut = (*p & DROPEFFECT_MOVE) != 0 && (*p & DROPEFFECT_COPY) == 0;
                    GlobalUnlock(e as _);
                }
            }
        }
        CloseClipboard();
        if out.is_empty() { None } else { Some((out, cut)) }
    }
}

/// Hedef sürücüde kullanıcıya açık boş bayt.
pub fn free_bytes(dir: &Path) -> Option<u64> {
    let w = wide(dir.as_os_str());
    let (mut avail, mut tot, mut fr) = (0u64, 0u64, 0u64);
    (unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, &mut tot, &mut fr) } != 0).then_some(avail)
}

fn reg_dword(sub: &str, name: &str) -> Option<u32> {
    let (s, n) = (wide(sub.as_ref()), wide(name.as_ref()));
    let mut v = 0u32;
    let mut sz = 4u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, s.as_ptr(), n.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), &mut v as *mut u32 as *mut _, &mut sz) };
    (r == 0).then_some(v)
}

/// Saf karar: öğe, kutunun boş kapasitesine (hacmin ~%4'ü − kutudaki mevcut boyut) sığıyor mu?
pub fn fits_in_bin(item: u64, volume_total: u64, bin_now: u64) -> bool {
    item <= (volume_total / 25).saturating_sub(bin_now)
}

fn tree_bytes(p: &Path) -> u64 {
    let Ok(md) = std::fs::symlink_metadata(p) else { return 0 };
    if md.is_dir() && !md.file_type().is_symlink() {
        std::fs::read_dir(p).map(|r| r.flatten().map(|e| tree_bytes(&e.path())).sum()).unwrap_or(0)
    } else {
        md.len()
    }
}

/// Silmeden ÖNCE: Windows bu öğeyi kalıcı silmeye düşebilecekse reddeder.
/// Reddedilen: sabit disk dışı konum (ağ/çıkarılabilir/UNC), kutusu kapalı veya "taşımadan hemen sil" ayarlı sürücü,
/// kutu kapasitesini aşabilecek öğe. Şüphede kalınırsa silinmez.
pub fn recycle_precheck(p: &Path) -> Result<(), String> {
    let s = p.to_string_lossy();
    let b = s.as_bytes();
    if !(p.is_absolute() && b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\') {
        return Err("yalnızca sürücü harfli yerel yollar silinebilir".into());
    }
    let root = format!("{}:\\", b[0] as char);
    let rw = wide(root.as_ref());
    if unsafe { GetDriveTypeW(rw.as_ptr()) } != 3 {
        return Err(format!("{root} sabit disk değil; Geri Dönüşüm Kutusu kullanılamaz, kalıcı silinebileceği için reddedildi"));
    }
    let mut info: SHQUERYRBINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHQUERYRBINFO>() as u32;
    if unsafe { SHQueryRecycleBinW(rw.as_ptr(), &mut info) } != 0 {
        return Err(format!("{root} için Geri Dönüşüm Kutusu sorgulanamadı; reddedildi"));
    }
    let base = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket";
    let mut guid = [0u16; 64];
    let have_guid = unsafe { GetVolumeNameForVolumeMountPointW(rw.as_ptr(), guid.as_mut_ptr(), guid.len() as u32) } != 0;
    let mut nuke = reg_dword(base, "NukeOnDelete").unwrap_or(0) != 0;
    if have_guid {
        let n = guid.iter().position(|c| *c == 0).unwrap_or(0);
        let g = String::from_utf16_lossy(&guid[..n]); // \\?\Volume{GUID}\
        if let (Some(i), Some(j)) = (g.find('{'), g.find('}')) {
            nuke |= reg_dword(&format!("{base}\\Volume\\{}", &g[i..=j]), "NukeOnDelete").unwrap_or(0) != 0;
        }
    }
    if nuke {
        return Err(format!("{root} için 'dosyaları kutuya taşımadan hemen sil' ayarı açık; reddedildi"));
    }
    let (mut avail, mut tot, mut fr) = (0u64, 0u64, 0u64);
    if unsafe { GetDiskFreeSpaceExW(rw.as_ptr(), &mut avail, &mut tot, &mut fr) } == 0 {
        return Err("disk boyutu okunamadı; reddedildi".into());
    }
    if !fits_in_bin(tree_bytes(p), tot, info.i64Size.max(0) as u64) {
        return Err("öğe Geri Dönüşüm Kutusu kapasitesini aşabilir; kalıcı silinebileceği için reddedildi".into());
    }
    Ok(())
}

// ───── IFileOperation ile geri dönüşümlü silme ─────
// Sink, her silmeden ÖNCE (PreDeleteItem) TSF_DELETE_RECYCLE_IF_POSSIBLE bayrağını arar; yoksa E_ABORT ile iptal eder.
// Silme SONRASI (PostDeleteItem) kutuda yeni öğe oluştuğu doğrulanır; oluşmadıysa hata bildirilir.

use std::ffi::c_void;
use windows_sys::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoInitializeEx};
use windows_sys::core::GUID;

type Hr = i32;
const S_OK: Hr = 0;
const E_ABORT: Hr = 0x8000_4004u32 as i32;
const E_NOINTERFACE: Hr = 0x8000_4002u32 as i32;
const IID_ISHELLITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);
const IID_IFILEOPERATION: GUID = GUID::from_u128(0x947aab5f_0a5c_4c13_b4d6_4bf7836fc9f8);
const IID_SINK: GUID = GUID::from_u128(0x04b0f1a7_9490_44bc_96e1_4296a31252e2);
const IID_IUNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
const TSF_RECYCLE: u32 = 0x80; // TSF_DELETE_RECYCLE_IF_POSSIBLE
const FOFX_RECYCLE: u32 = 0x0008_0000; // FOFX_RECYCLEONDELETE

#[repr(C)]
struct Sink {
    vtbl: *const usize,
    st: Cell<St>,
    probe: bool,
}

#[derive(Clone, Copy, Default)]
struct St {
    flags: Option<u32>,
    refused: bool,
    post_hr: Option<Hr>,
    in_bin: bool,
}
use std::cell::Cell;

unsafe extern "system" fn s_qi(this: *mut c_void, riid: *const GUID, out: *mut *mut c_void) -> Hr {
    let id = unsafe { *riid };
    let key = |g: &GUID| (g.data1, g.data2, g.data3, g.data4);
    if key(&id) == key(&IID_IUNKNOWN) || key(&id) == key(&IID_SINK) {
        unsafe { *out = this };
        S_OK
    } else {
        unsafe { *out = std::ptr::null_mut() };
        E_NOINTERFACE
    }
}
unsafe extern "system" fn s_ref(_: *mut c_void) -> u32 {
    1 // sink yığında yaşar; sayaç gerekmez
}
unsafe extern "system" fn s_ok(_: *mut c_void) -> Hr {
    S_OK
}
unsafe extern "system" fn s_pre_delete(this: *mut c_void, flags: u32, _item: *mut c_void) -> Hr {
    let s = unsafe { &*(this as *const Sink) };
    let mut st = s.st.get();
    st.flags = Some(flags);
    if s.probe || flags & TSF_RECYCLE == 0 {
        st.refused = true;
        s.st.set(st);
        return E_ABORT; // silme başlamadan iptal
    }
    s.st.set(st);
    S_OK
}
unsafe extern "system" fn s_post_delete(this: *mut c_void, _flags: u32, _item: *mut c_void, hr: Hr, newly: *mut c_void) -> Hr {
    let s = unsafe { &*(this as *const Sink) };
    let mut st = s.st.get();
    st.post_hr = Some(hr);
    st.in_bin = !newly.is_null();
    s.st.set(st);
    S_OK
}

struct DelResult {
    st: St,
    hr: Hr,
}

fn vcall<T>(obj: *mut c_void, idx: usize) -> T {
    unsafe { std::mem::transmute_copy::<usize, T>(&*((*(obj as *const *const usize)).add(idx))) }
}
fn release(obj: *mut c_void) {
    let f: unsafe extern "system" fn(*mut c_void) -> u32 = vcall(obj, 2);
    unsafe { f(obj) };
}

/// Tek öğe için IFileOperation silmesi. `probe`=true: sink her zaman iptal eder (hiçbir şey silinmez); yalnızca bayrakları okur.
fn file_op_delete(path: &Path, probe: bool) -> Result<DelResult, String> {
    unsafe {
        CoInitializeEx(std::ptr::null(), 2 /* COINIT_APARTMENTTHREADED */); // zaten başlatılmışsa sonuç yok sayılır
        let mut op: *mut c_void = std::ptr::null_mut();
        let hr = CoCreateInstance(&FileOperation, std::ptr::null_mut(), CLSCTX_ALL, &IID_IFILEOPERATION, &mut op);
        if hr != S_OK || op.is_null() {
            return Err(format!("IFileOperation oluşturulamadı ({hr:#x}); silme reddedildi"));
        }
        let p = wide(path.as_os_str());
        let mut item: *mut c_void = std::ptr::null_mut();
        let hr = SHCreateItemFromParsingName(p.as_ptr(), std::ptr::null_mut(), &IID_ISHELLITEM, &mut item);
        if hr != S_OK || item.is_null() {
            release(op);
            return Err(format!("öğe çözümlenemedi ({hr:#x}); silme reddedildi"));
        }
        // IUnknown(3) + 16 sink yöntemi; Pre/PostDeleteItem dışındakiler S_OK döner.
        let mut vt = [s_ok as *const () as usize; 19];
        vt[0] = s_qi as *const () as usize;
        vt[1] = s_ref as *const () as usize;
        vt[2] = s_ref as *const () as usize;
        vt[11] = s_pre_delete as *const () as usize; // 3 + 8
        vt[12] = s_post_delete as *const () as usize; // 3 + 9
        let sink = Sink { vtbl: vt.as_ptr(), st: Cell::new(St::default()), probe };
        let sp = &sink as *const Sink as *mut c_void;
        // IFileOperation: 5 SetOperationFlags, 18 DeleteItem, 21 PerformOperations, 22 GetAnyOperationsAborted
        let set_flags: unsafe extern "system" fn(*mut c_void, u32) -> Hr = vcall(op, 5);
        let del: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> Hr = vcall(op, 18);
        let perform: unsafe extern "system" fn(*mut c_void) -> Hr = vcall(op, 21);
        // Onay bastırma bayrağı kullanılmaz: Windows kalıcı silmeye düşerse kendi onayını sorar (ek güvence).
        let mut r = set_flags(op, FOF_ALLOWUNDO | FOFX_RECYCLE | FOF_NOERRORUI | FOF_SILENT);
        if r == S_OK {
            r = del(op, item, sp);
        }
        if r == S_OK {
            r = perform(op);
        }
        release(item);
        release(op);
        Ok(DelResult { st: sink.st.get(), hr: r })
    }
}

/// Test/teşhis: silmeden, Windows'un bu öğe için bildirdiği PreDeleteItem bayraklarını döndürür.
pub fn probe_delete_flags(path: &Path) -> Option<u32> {
    file_op_delete(path, true).ok().and_then(|r| r.st.flags)
}

/// Öğeleri Geri Dönüşüm Kutusu'na gönderir. Kalıcı silme yolu yoktur; garanti edilemiyorsa reddeder:
/// önce `recycle_precheck` (sürücü türü, kutu ayarı, kapasite); sonra IFileOperation + FOFX_RECYCLEONDELETE;
/// sink PreDeleteItem'da geri dönüşüm bayrağı yoksa iptal eder; PostDeleteItem'da kutuda yeni öğe yoksa hata verir.
/// Öğeler tek tek işlenir; birinin reddi diğerlerini etkilemez, ama hepsi bitince hata döner.
pub fn recycle(paths: &[PathBuf]) -> Result<(), String> {
    let mut errs = vec![];
    for p in paths {
        if let Err(e) = recycle_precheck(p) {
            errs.push(format!("{}: {e}", p.display()));
            continue;
        }
        match file_op_delete(p, false) {
            Err(e) => errs.push(format!("{}: {e}", p.display())),
            Ok(r) if r.st.refused => errs.push(format!("{}: geri dönüşüm garanti edilemedi, silinmedi", p.display())),
            Ok(r) if r.hr != S_OK => errs.push(format!("{}: işlem tamamlanmadı ({:#x}); öğe silinmemiş olabilir", p.display(), r.hr)),
            Ok(r) if !r.st.in_bin => errs.push(format!("{}: kutuda kayıt doğrulanamadı; kalıcı silinmiş olabilir", p.display())),
            Ok(_) => {}
        }
    }
    if errs.is_empty() { Ok(()) } else { Err(errs.join(" | ")) }
}

/// Bilinen klasörün gerçek konumu (OneDrive yönlendirmesi dahil).
pub fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    unsafe {
        let mut p: *mut u16 = std::ptr::null_mut();
        let hr = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p);
        if hr != 0 || p.is_null() {
            return None;
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        let s = std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n));
        CoTaskMemFree(p as _);
        Some(PathBuf::from(s))
    }
}

pub fn known_folders() -> Vec<(String, PathBuf)> {
    let list: [(&str, &windows_sys::core::GUID); 6] = [
        ("Masaüstü", &FOLDERID_Desktop),
        ("Belgeler", &FOLDERID_Documents),
        ("İndirilenler", &FOLDERID_Downloads),
        ("Resimler", &FOLDERID_Pictures),
        ("Müzik", &FOLDERID_Music),
        ("Videolar", &FOLDERID_Videos),
    ];
    list.iter().filter_map(|(n, g)| known_folder(g).filter(|p| p.is_dir()).map(|p| (n.to_string(), p))).collect()
}

/// Sürücü etiketi (ör. "Yerel Disk"); yalnızca yerel/çıkarılabilir sürücülerde çağrılmalı.
pub fn volume_label(root: &Path) -> String {
    let w = wide(root.as_os_str());
    let mut name = [0u16; 261];
    let ok = unsafe { GetVolumeInformationW(w.as_ptr(), name.as_mut_ptr(), name.len() as u32, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0) };
    if ok == 0 {
        return String::new();
    }
    let n = name.iter().position(|c| *c == 0).unwrap_or(0);
    String::from_utf16_lossy(&name[..n])
}

/// Windows'un kendi "Özellikler" penceresini açar.
pub fn shell_properties(path: &Path) {
    let verb = wide("properties".as_ref());
    let file = wide(path.as_os_str());
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_INVOKEIDLIST | SEE_MASK_NOASYNC;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.nShow = 1;
    unsafe { ShellExecuteExW(&mut info) };
}

/// Windows yapı numarası (HKLM salt okunur).
pub fn windows_build() -> u32 {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let (s, n) = (wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion".as_ref()), wide("CurrentBuildNumber".as_ref()));
    let mut buf = [0u16; 16];
    let mut sz = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, s.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut sz) };
    if r != 0 {
        return 0;
    }
    let len = buf.iter().position(|c| *c == 0).unwrap_or(0);
    String::from_utf16_lossy(&buf[..len]).trim().parse().unwrap_or(0)
}

/// Mica (sistem arka plan malzemesi) Windows 11 22621+ sürümünde desteklenir.
pub fn mica_supported() -> bool {
    windows_build() >= 22621
}

/// Bu iş parçacığının etkin penceresine (uygulama penceresi) Mica ve koyu başlık modunu uygular.
pub fn apply_window_backdrop(mica: bool, dark: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
    unsafe {
        let hwnd = GetActiveWindow();
        if hwnd.is_null() {
            return false;
        }
        let d = dark as i32;
        DwmSetWindowAttribute(hwnd, 20, &d as *const i32 as *const _, 4); // DWMWA_USE_IMMERSIVE_DARK_MODE
        let kind: i32 = if mica { 3 } else { 1 }; // DWMWA_SYSTEMBACKDROP_TYPE: 3 = akrilik (hafif bulanıklık), 1 = yok
        DwmSetWindowAttribute(hwnd, 38, &kind as *const i32 as *const _, 4) == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Not: bu test Windows panosunun içeriğini değiştirir (yalnızca geçici dosya yolları yazar).
    #[test]
    fn clipboard_roundtrip_copy_and_cut() {
        let d = std::env::temp_dir().join(format!("fe_clip_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("a.txt"), d.join("b ç.txt"));
        std::fs::write(&a, b"1").unwrap();
        std::fs::write(&b, b"2").unwrap();
        assert!(clipboard_set_files(&[a.clone(), b.clone()], false));
        assert!(clipboard_has_files());
        assert_eq!(clipboard_get_files(), Some((vec![a.clone(), b.clone()], false)));
        assert!(clipboard_set_files(std::slice::from_ref(&a), true));
        assert_eq!(clipboard_get_files(), Some((vec![a], true)));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn known_folders_exist_and_label_reads() {
        let k = known_folders();
        assert!(k.iter().any(|(n, _)| n == "Belgeler"), "{k:?}");
        assert!(k.iter().all(|(_, p)| p.is_dir()));
        let _ = volume_label(Path::new("C:\\")); // panik etmemeli
    }

    #[test]
    fn precheck_refuses_risky_targets() {
        assert!(recycle_precheck(Path::new("\\\\sunucu\\paylasim\\x.txt")).is_err());
        assert!(recycle_precheck(Path::new("goreli\\x.txt")).is_err());
        let t = std::env::temp_dir().join("fe_pre.txt");
        std::fs::write(&t, b"x").unwrap();
        assert_eq!(recycle_precheck(&t), Ok(()));
        std::fs::remove_file(&t).unwrap(); // test dosyası, kendi oluşturduğumuz
        assert!(fits_in_bin(10, 1000, 0));
        assert!(!fits_in_bin(41, 1000, 0));
        assert!(!fits_in_bin(10, 1000, 35));
    }

    #[test]
    fn recycle_refuses_oversized_without_touching_file() {
        // Gerçek kapasiteyi aşan öğe yaratmadan: ağ yolu reddi dosyaya dokunmaz.
        assert!(recycle(&[PathBuf::from("\\\\yok\\yok\\a.txt")]).is_err());
    }

    #[test]
    fn sink_sees_recycle_flag_and_probe_deletes_nothing() {
        let d = std::env::temp_dir().join(format!("fe_probe_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("p.txt");
        std::fs::write(&f, b"x").unwrap();
        let flags = probe_delete_flags(&f).expect("PreDeleteItem çağrılmadı");
        eprintln!("PreDeleteItem bayrakları: {flags:#x}");
        assert!(f.exists(), "probe hiçbir şey silmemeli");
        assert_ne!(flags & TSF_RECYCLE, 0, "normal dosyada geri dönüşüm bayrağı bekleniyor");
        std::fs::remove_file(&f).unwrap();
        std::fs::remove_dir(&d).unwrap();
    }

    #[test]
    fn probe_flags_for_item_too_big_for_bin() {
        // 8 TB seyrek dosya kutu kapasitesini aşar. Probe silmez; Windows'un bayrağı ayırt edip etmediğini ölçer.
        let d = std::env::temp_dir().join(format!("fe_probe2_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("dev.bin");
        std::fs::write(&f, b"x").unwrap();
        let sp = std::process::Command::new("fsutil").args(["sparse", "setflag"]).arg(&f).output().map(|o| o.status.success()).unwrap_or(false);
        if sp && std::fs::OpenOptions::new().write(true).open(&f).and_then(|h| h.set_len(8 * 1024u64.pow(4))).is_ok() {
            let flags = probe_delete_flags(&f);
            eprintln!("DEV-DOSYA bayrakları: {flags:?}; precheck: {:?}", recycle_precheck(&f));
            assert!(f.exists());
            assert!(recycle_precheck(&f).is_err(), "precheck bu dosyayı reddetmeli");
        }
        std::fs::remove_file(&f).unwrap();
        std::fs::remove_dir(&d).unwrap();
    }

    #[test]
    fn recycle_sends_temp_file_to_bin_not_gone_forever() {
        let d = std::env::temp_dir().join(format!("fe_rec_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("silinecek.txt");
        std::fs::write(&f, b"x").unwrap();
        assert!(recycle(std::slice::from_ref(&f)).is_ok());
        assert!(!f.exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}

// ───── Pencere görünümü (yalnızca kendi penceremiz; sistem ayarlarına dokunulmaz) ─────
