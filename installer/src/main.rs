//! NoxPath kurulum/kaldırma programı (yalnızca kullanıcı kapsamı, yönetici izni gerekmez).
//! Kurulum: %LOCALAPPDATA%\Programs\NoxPath, Başlat menüsü kısayolu, Ayarlar > Uygulamalar kaydı.
//! Kaldırma: önce uygulamanın `--restore-integration` komutuyla (yalnızca bu exe'ye ait) entegrasyonu geri alır.
//! Windows Gezgini, Defender ve dosya ilişkilerine dokunmaz.
#![windows_subsystem = "windows"]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::System::Com::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW;

const VERSION: &str = "1.0.0-beta.1";
const APP_EXE: &str = "NoxPath.exe";
const UNINSTALL_EXE: &str = "Uninstall.exe";
const LEGACY_UNINST_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\FastExplorer";
const UNINST_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\NoxPath";
/// Yük: derleme zamanında gömülen, doğrulanmış release exe.
static PAYLOAD: &[u8] = include_bytes!("../../dist/NoxPath-Portable.exe");

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn ask(silent: bool, text: &str, flags: u32) -> bool {
    if silent {
        return true;
    }
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("NoxPath Kurulumu").as_ptr(), flags) == 6 }
}
fn info(silent: bool, text: &str, icon: u32) {
    if !silent {
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("NoxPath Kurulumu").as_ptr(), icon) };
    }
}

/// Eski FastExplorer kurulumu var mı? Yalnızca okunur; eski kuruluma dokunulmaz.
fn legacy_installed() -> bool {
    let k = wide(LEGACY_UNINST_KEY);
    unsafe {
        let mut h: HKEY = std::ptr::null_mut();
        let r = RegOpenKeyExW(HKEY_CURRENT_USER, k.as_ptr(), 0, KEY_READ, &mut h);
        if r == 0 {
            RegCloseKey(h);
        }
        r == 0
    }
}

fn install_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Programs").join("NoxPath")
}
fn start_menu_link() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Microsoft\\Windows\\Start Menu\\Programs\\NoxPath.lnk")
}

fn set_reg(name: &str, val: &str) {
    let (k, n, v) = (wide(UNINST_KEY), wide(name), wide(val));
    unsafe {
        let mut h: HKEY = std::ptr::null_mut();
        if RegCreateKeyExW(HKEY_CURRENT_USER, k.as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut h, std::ptr::null_mut()) == 0 {
            RegSetValueExW(h, n.as_ptr(), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32);
            RegCloseKey(h);
        }
    }
}
fn set_reg_dword(name: &str, val: u32) {
    let (k, n) = (wide(UNINST_KEY), wide(name));
    unsafe {
        let mut h: HKEY = std::ptr::null_mut();
        if RegCreateKeyExW(HKEY_CURRENT_USER, k.as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut h, std::ptr::null_mut()) == 0 {
            RegSetValueExW(h, n.as_ptr(), 0, REG_DWORD, &val as *const u32 as *const u8, 4);
            RegCloseKey(h);
        }
    }
}

/// IShellLinkW + IPersistFile (vtable çağrıları): Başlat menüsü kısayolu.
fn make_shortcut(link: &Path, target: &Path) -> bool {
    type Hr = i32;
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let clsid = windows_sys::core::GUID::from_u128(0x00021401_0000_0000_C000_000000000046);
        let iid_link = windows_sys::core::GUID::from_u128(0x000214F9_0000_0000_C000_000000000046);
        let iid_file = windows_sys::core::GUID::from_u128(0x0000010B_0000_0000_C000_000000000046);
        let mut sl: *mut std::ffi::c_void = std::ptr::null_mut();
        if CoCreateInstance(&clsid, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &iid_link, &mut sl) != 0 || sl.is_null() {
            return false;
        }
        let vt = *(sl as *const *const usize);
        let call_w = |idx: usize, arg: &Vec<u16>| {
            let f: unsafe extern "system" fn(*mut std::ffi::c_void, *const u16) -> Hr = std::mem::transmute(*vt.add(idx));
            f(sl, arg.as_ptr())
        };
        let mut ok = call_w(20, &wide(&target.to_string_lossy())) == 0; // SetPath
        ok &= call_w(9, &wide(&target.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())) == 0; // SetWorkingDirectory
        ok &= call_w(7, &wide("NoxPath dosya yöneticisi")) == 0; // SetDescription
        let seticon: unsafe extern "system" fn(*mut std::ffi::c_void, *const u16, i32) -> Hr = std::mem::transmute(*vt.add(17));
        seticon(sl, wide(&target.to_string_lossy()).as_ptr(), 0);
        let mut pf: *mut std::ffi::c_void = std::ptr::null_mut();
        let qi: unsafe extern "system" fn(*mut std::ffi::c_void, *const windows_sys::core::GUID, *mut *mut std::ffi::c_void) -> Hr = std::mem::transmute(*vt.add(0));
        if qi(sl, &iid_file, &mut pf) == 0 && !pf.is_null() {
            let pvt = *(pf as *const *const usize);
            let save: unsafe extern "system" fn(*mut std::ffi::c_void, *const u16, i32) -> Hr = std::mem::transmute(*pvt.add(6));
            ok &= save(pf, wide(&link.to_string_lossy()).as_ptr(), 1) == 0;
            let rel: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32 = std::mem::transmute(*pvt.add(2));
            rel(pf);
        } else {
            ok = false;
        }
        let rel: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32 = std::mem::transmute(*vt.add(2));
        rel(sl);
        ok
    }
}

fn install(silent: bool) -> Result<(), String> {
    let dir = install_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
    let app = dir.join(APP_EXE);
    // Çalışan bir kopya dosyayı kilitler: yazma hatası kullanıcıya anlatılır, yarım dosya bırakılmaz.
    let tmp = dir.join("NoxPath.exe.yeni");
    std::fs::write(&tmp, PAYLOAD).map_err(|e| format!("Dosya yazılamadı: {e}"))?;
    if let Err(e) = std::fs::rename(&tmp, &app) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("NoxPath çalışıyor olabilir; kapatıp yeniden deneyin. ({e})"));
    }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    std::fs::copy(&me, dir.join(UNINSTALL_EXE)).map_err(|e| format!("Kaldırıcı yazılamadı: {e}"))?;
    let link = start_menu_link();
    if let Some(p) = link.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if !make_shortcut(&link, &app) {
        info(silent, "Başlat menüsü kısayolu oluşturulamadı; uygulama yine de kuruldu.", 0x30);
    }
    let d = dir.to_string_lossy().into_owned();
    set_reg("DisplayName", "NoxPath");
    set_reg("DisplayVersion", VERSION);
    set_reg("Publisher", "NoxPath");
    set_reg("InstallLocation", &d);
    set_reg("DisplayIcon", &app.to_string_lossy());
    set_reg("UninstallString", &format!("\"{}\" --uninstall", dir.join(UNINSTALL_EXE).display()));
    set_reg("QuietUninstallString", &format!("\"{}\" --uninstall /S", dir.join(UNINSTALL_EXE).display()));
    set_reg_dword("NoModify", 1);
    set_reg_dword("NoRepair", 1);
    set_reg_dword("EstimatedSize", (PAYLOAD.len() as u32 * 2) / 1024);
    Ok(())
}

fn uninstall(silent: bool) -> Result<(), String> {
    let dir = install_dir();
    let app = dir.join(APP_EXE);
    // 1) Önceki Explorer/klasör ayarlarını geri yükle (yalnızca bu exe'ye bağlı kayıtlar).
    if app.is_file() {
        let _ = std::process::Command::new(&app).arg("--restore-integration").creation_flags(0x0800_0000).status();
    }
    // 2) Uygulama çalışıyorsa silinemez; kullanıcıya bildir.
    if app.is_file() && std::fs::remove_file(&app).is_err() {
        return Err("NoxPath çalışıyor. Önce kapatın, sonra kaldırmayı yeniden deneyin.".into());
    }
    let _ = std::fs::remove_file(start_menu_link());
    let k = wide(UNINST_KEY);
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, k.as_ptr()) };
    // 3) Kaldırıcı kendini silemez: süreç bitince bir yardımcı komut klasörü temizler.
    let cmd = format!("ping -n 3 127.0.0.1 >nul & del /f /q \"{0}\\{1}\" & rmdir \"{0}\"", dir.display(), UNINSTALL_EXE);
    let _ = std::process::Command::new("cmd").raw_arg(format!("/c {cmd}")).creation_flags(0x0800_0000).spawn();
    let _ = silent;
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let silent = args.iter().any(|a| a.eq_ignore_ascii_case("/S") || a.eq_ignore_ascii_case("--silent"));
    let uninst = args.iter().any(|a| a == "--uninstall")
        || std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.eq_ignore_ascii_case(UNINSTALL_EXE))).unwrap_or(false);
    let dir = install_dir();
    if uninst {
        if !ask(silent, "NoxPath bilgisayarınızdan kaldırılsın mı?\n\nÖnceki varsayılan klasör yöneticisi ayarları (varsa) geri yüklenir. Kişisel ayarlarınız (%APPDATA%\\NoxPath) silinmez.", 0x24) {
            return;
        }
        match uninstall(silent) {
            Ok(()) => info(silent, "NoxPath kaldırıldı.", 0x40),
            Err(e) => {
                info(silent, &e, 0x10);
                std::process::exit(1)
            }
        }
        return;
    }
    let text = format!(
        "NoxPath {VERSION} kurulacak.\n\nKurulum klasörü:\n{}\n\n• Yönetici izni gerekmez (yalnızca bu kullanıcı için).\n• Başlat menüsüne kısayol eklenir; Ayarlar > Uygulamalar'dan kaldırılabilir.\n• Windows Gezgini, Defender ve dosya ilişkilerine dokunulmaz. Varsayılan klasör yöneticisi özelliği yalnızca uygulamadaki Ayarlar'dan, onayınızla açılır.\n\nDevam edilsin mi?",
        dir.display()
    ) + if legacy_installed() {
        "\n\nEski FastExplorer kurulumu bulundu; ona dokunulmayacak. Ayarlarınız ve (varsa) varsayılan klasör yöneticisi kaydınız NoxPath ilk açılışta, onayınızla taşınır. Eski uygulamayı sonra Ayarlar > Uygulamalar'dan kaldırabilirsiniz."
    } else {
        ""
    };
    if !ask(silent, &text, 0x24) {
        return;
    }
    match install(silent) {
        Ok(()) => {
            if ask(silent, "Kurulum tamamlandı.\n\nNoxPath şimdi başlatılsın mı?", 0x24) && !silent {
                let _ = std::process::Command::new(dir.join(APP_EXE)).spawn();
            }
        }
        Err(e) => {
            info(silent, &format!("Kurulum başarısız:\n{e}"), 0x10);
            std::process::exit(1)
        }
    }
}
