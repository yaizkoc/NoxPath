//! İsteğe bağlı "varsayılan klasör yöneticisi" entegrasyonu.
//!
//! Yalnızca `HKEY_CURRENT_USER` altına yazar (yönetici yetkisi yok). Dosya türü ilişkilerine,
//! `explorer.exe`'ye, Defender'a ve `HKLM`'ye dokunmaz. Yalnızca `Directory` ve `Drive` sınıflarının
//! `shell` anahtarında kendi "NoxPath" fiilini ekler ve o anahtarın varsayılan fiilini ona çevirir.
//! Önceki varsayılan değer yazmadan önce yedeklenir; `disable` her şeyi eski haline getirir.
use std::path::Path;
use windows_sys::Win32::System::Registry::*;

const CLASSES: [&str; 2] = ["Directory", "Drive"];
/// Yedekte "bu değer yoktu" işareti.
/// "Bu Bilgisayar" kabuk klasörü. Yalnızca kendi statik fiilimiz eklenir; çift tıklama davranışı değiştirilmez.
const PC_CLSID: &str = "{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
const NONE: &str = "\u{1}none";

/// Kayıt defteri kökleri. Üretimde gerçek yollar; test derlemesi ve birim testleri geçici yollar kullanır.
pub struct Root {
    pub classes: String,
    pub backup: String,
    /// Kabuk fiilinin anahtar adı (ve varsayılan fiil değeri).
    pub verb: String,
}

impl Root {
    /// Gerçek kullanıcı sınıfları. `testkit` derlemesi gerçek kayıt defterine ASLA yazmaz.
    pub fn live() -> Root {
        if cfg!(feature = "testkit") {
            Root { classes: "Software\\NoxPathTest\\Classes".into(), backup: "Software\\NoxPathTest\\Integration".into(), verb: "NoxPath".into() }
        } else {
            Root { classes: "Software\\Classes".into(), backup: "Software\\NoxPath\\Integration".into(), verb: "NoxPath".into() }
        }
    }

    /// Eski adla (FastExplorer) yapılmış entegrasyon: yalnızca taşıma/geri alma için okunur.
    pub fn legacy() -> Root {
        if cfg!(feature = "testkit") {
            Root { classes: "Software\\NoxPathTest\\LegacyClasses".into(), backup: "Software\\NoxPathTest\\LegacyIntegration".into(), verb: "FastExplorer".into() }
        } else {
            Root { classes: "Software\\Classes".into(), backup: "Software\\FastExplorer\\Integration".into(), verb: "FastExplorer".into() }
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Status {
    Off,
    On,
    /// Kurulu ama komut başka bir exe yolunu gösteriyor (uygulama taşınmış); yeniden etkinleştirin.
    Stale,
    /// Yarım kalmış kurulum; devre dışı bırakmak güvenlidir.
    Partial,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn get_str(sub: &str, name: Option<&str>) -> Option<String> {
    let (s, n) = (wide(sub), name.map(wide));
    let np = n.as_ref().map_or(std::ptr::null(), |v| v.as_ptr());
    let mut sz = 0u32;
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, s.as_ptr(), np, RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut sz) != 0 || sz == 0 {
            return None;
        }
        let mut buf = vec![0u16; (sz as usize).div_ceil(2)];
        if RegGetValueW(HKEY_CURRENT_USER, s.as_ptr(), np, RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut sz) != 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }
}

fn set_str(sub: &str, name: Option<&str>, val: &str) -> Result<(), String> {
    let (s, n, v) = (wide(sub), name.map(wide), wide(val));
    unsafe {
        let mut k: HKEY = std::ptr::null_mut();
        let r = RegCreateKeyExW(HKEY_CURRENT_USER, s.as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE | KEY_CREATE_SUB_KEY, std::ptr::null(), &mut k, std::ptr::null_mut());
        if r != 0 {
            return Err(format!("anahtar oluşturulamadı ({r}): {sub}"));
        }
        let np = n.as_ref().map_or(std::ptr::null(), |x| x.as_ptr());
        let r = RegSetValueExW(k, np, 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32);
        RegCloseKey(k);
        if r != 0 {
            return Err(format!("değer yazılamadı ({r}): {sub}"));
        }
    }
    Ok(())
}

fn del_value(sub: &str, name: Option<&str>) {
    let (s, n) = (wide(sub), name.map(wide));
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, s.as_ptr(), n.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) };
}

fn key_exists(sub: &str) -> bool {
    let s = wide(sub);
    unsafe {
        let mut k: HKEY = std::ptr::null_mut();
        let r = RegOpenKeyExW(HKEY_CURRENT_USER, s.as_ptr(), 0, KEY_READ, &mut k);
        if r == 0 {
            RegCloseKey(k);
        }
        r == 0
    }
}

/// Yalnızca bu dosyada sabit kodlanmış, kendi oluşturduğumuz anahtarlar silinir.
fn del_tree(sub: &str) {
    let s = wide(sub);
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, s.as_ptr()) };
}

fn shell_key(root: &Root, cls: &str) -> String {
    format!("{}\\{cls}\\shell", root.classes)
}
fn verb_key(root: &Root, cls: &str) -> String {
    format!("{}\\{}", shell_key(root, cls), root.verb)
}
fn command_for(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}
fn pc_verb_key(root: &Root) -> String {
    format!("{}\\CLSID\\{PC_CLSID}\\shell\\{}", root.classes, root.verb)
}
fn pc_command_for(exe: &Path) -> String {
    format!("\"{}\" --computer", exe.display())
}

pub fn status(root: &Root, exe: &Path) -> Status {
    let have_backup = key_exists(&root.backup);
    let verbs: Vec<Option<String>> = CLASSES.iter().map(|c| get_str(&format!("{}\\command", verb_key(root, c)), None)).collect();
    let defaults_ok = CLASSES.iter().all(|c| get_str(&shell_key(root, c), None).as_deref() == Some(root.verb.as_str()));
    let pc = get_str(&format!("{}\\command", pc_verb_key(root)), None);
    if !have_backup && verbs.iter().all(|v| v.is_none()) && pc.is_none() {
        return Status::Off;
    }
    if !have_backup || verbs.iter().any(|v| v.is_none()) || pc.is_none() || !defaults_ok {
        return Status::Partial;
    }
    let want = command_for(exe);
    if verbs.iter().all(|v| v.as_deref() == Some(want.as_str())) && pc.as_deref() == Some(pc_command_for(exe).as_str()) { Status::On } else { Status::Stale }
}

/// Etkinleştirir. Kullanıcı onayı çağıran tarafta alınır; burada hiçbir soru sorulmaz.
pub fn enable(root: &Root, exe: &Path) -> Result<(), String> {
    if !exe.is_file() {
        return Err("uygulama yolu bulunamadı".into());
    }
    let st = status(root, exe);
    // Bize ait olmayan aynı adlı fiil varsa (yedek yok) dokunma.
    if !key_exists(&root.backup) && (key_exists(&pc_verb_key(root)) || CLASSES.iter().any(|c| key_exists(&verb_key(root, c)))) {
        return Err("aynı adlı başka bir kayıt var; üzerine yazılmadı".into());
    }
    // 1) Yedek (yalnızca ilk kurulumda; yeniden etkinleştirmede özgün yedek korunur).
    if !key_exists(&root.backup) {
        for c in CLASSES {
            let prev = get_str(&shell_key(root, c), None).filter(|v| *v != root.verb).unwrap_or_else(|| NONE.into());
            set_str(&root.backup, Some(c), &prev)?;
        }
    }
    // 2) Fiil + komut, 3) varsayılan fiil.
    let res = (|| -> Result<(), String> {
        for c in CLASSES {
            let vk = verb_key(root, c);
            set_str(&vk, None, &format!("{} ile aç", root.verb))?;
            set_str(&vk, Some("Icon"), &format!("\"{}\",0", exe.display()))?;
            set_str(&format!("{vk}\\command"), None, &command_for(exe))?;
            set_str(&shell_key(root, c), None, &root.verb)?;
        }
        let pk = pc_verb_key(root);
        set_str(&pk, None, &format!("{} ile aç", root.verb))?;
        set_str(&pk, Some("Icon"), &format!("\"{}\",0", exe.display()))?;
        set_str(&format!("{pk}\\command"), None, &pc_command_for(exe))?;
        Ok(())
    })();
    if let Err(e) = res {
        let _ = disable(root);
        return Err(e);
    }
    if status(root, exe) != Status::On {
        let _ = disable(root);
        return Err(format!("doğrulama başarısız (önceki durum {st:?}); geri alındı"));
    }
    Ok(())
}

/// Tamamen geri alır: önceki varsayılan fiili geri yazar, kendi fiil anahtarlarımızı ve yedeği siler.
pub fn disable(root: &Root) -> Result<(), String> {
    if !key_exists(&root.backup) {
        let ours = key_exists(&pc_verb_key(root)) || CLASSES.iter().any(|c| key_exists(&verb_key(root, c)));
        return if ours { Err("yedek bulunamadı; kayıtlar bize ait görünmediği için silinmedi".into()) } else { Ok(()) };
    }
    for c in CLASSES {
        let sk = shell_key(root, c);
        // Kullanıcı bu arada varsayılanı başka bir şeye çevirdiyse ona dokunma.
        if get_str(&sk, None).as_deref() == Some(root.verb.as_str()) {
            match get_str(&root.backup, Some(c)) {
                Some(p) if p != NONE => set_str(&sk, None, &p)?,
                _ => del_value(&sk, None),
            }
        }
        del_tree(&verb_key(root, c));
    }
    del_tree(&pc_verb_key(root));
    // Bu fiil için oluşmuş olabilecek boş üst anahtarları temizle; içinde başka şey varsa silme başarısız olur ve kalır.
    for p in [format!("{}\\CLSID\\{PC_CLSID}\\shell", root.classes), format!("{}\\CLSID\\{PC_CLSID}", root.classes)] {
        let w = wide(&p);
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, w.as_ptr()) };
    }
    del_tree(&root.backup);
    Ok(())
}

/// Eski FastExplorer entegrasyonu var mı? (yalnızca okur)
pub fn legacy_present(legacy: &Root) -> bool {
    key_exists(&legacy.backup)
}

/// Eski kaydı tamamen geri alır (önceki varsayılan fiil geri yazılır, eski anahtarlar silinir) ve yeni adla etkinleştirir.
/// Çağıran, kullanıcıdan onay almış olmalıdır. Eski kayıt geri alınamazsa yeni kayıt yazılmaz.
pub fn migrate_legacy(legacy: &Root, new: &Root, exe: &Path) -> Result<(), String> {
    disable(legacy)?;
    enable(new, exe)
}

/// Kaldırıcı için: yalnızca kayıtlı komut BU exe'yi gösteriyorsa geri alır (örn. geliştirme klasöründeki
/// başka bir exe'ye bağlı kurulumlara dokunmaz). `Ok(true)` = geri alındı.
pub fn restore_if_ours(root: &Root, exe: &Path) -> Result<bool, String> {
    let ours = get_str(&format!("{}\\command", verb_key(root, CLASSES[0])), None).is_some_and(|c| c.starts_with(&format!("\"{}\"", exe.display())));
    if ours { disable(root).map(|_| true) } else { Ok(false) }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Guard(String);
    impl Drop for Guard {
        fn drop(&mut self) {
            del_tree(&self.0);
            // Boş kalan üst test anahtarını sil (başka test hâlâ kullanıyorsa başarısız olur, sorun değil).
            let p = wide("Software\\NoxPathUnitTest");
            unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, p.as_ptr()) };
        }
    }
    fn root(tag: &str) -> (Root, Guard) {
        let base = format!("Software\\NoxPathUnitTest\\{}_{tag}", std::process::id());
        (Root { classes: format!("{base}\\Classes"), backup: format!("{base}\\Integration"), verb: "NoxPath".into() }, Guard(base))
    }
    fn exe() -> std::path::PathBuf {
        std::env::current_exe().unwrap()
    }

    #[test]
    fn enable_disable_roundtrip_without_prior_default() {
        let (r, _g) = root("a");
        let e = exe();
        assert_eq!(status(&r, &e), Status::Off);
        enable(&r, &e).unwrap();
        assert_eq!(status(&r, &e), Status::On);
        for c in CLASSES {
            assert_eq!(get_str(&shell_key(&r, c), None).as_deref(), Some("NoxPath"));
            assert_eq!(get_str(&format!("{}\\command", verb_key(&r, c)), None), Some(command_for(&e)));
        }
        assert_eq!(get_str(&format!("{}\\command", pc_verb_key(&r)), None), Some(pc_command_for(&e)));
        enable(&r, &e).unwrap(); // idempotent
        disable(&r).unwrap();
        assert_eq!(status(&r, &e), Status::Off);
        assert!(!key_exists(&pc_verb_key(&r)));
        assert!(!key_exists(&format!("{}\\CLSID\\{PC_CLSID}", r.classes)), "boş üst anahtar kalmamalı");
        for c in CLASSES {
            assert_eq!(get_str(&shell_key(&r, c), None), None);
            assert!(!key_exists(&verb_key(&r, c)));
        }
        assert!(!key_exists(&r.backup));
        disable(&r).unwrap(); // idempotent
    }

    #[test]
    fn prior_default_is_restored() {
        let (r, _g) = root("b");
        let e = exe();
        set_str(&shell_key(&r, "Directory"), None, "open").unwrap();
        enable(&r, &e).unwrap();
        enable(&r, &e).unwrap(); // yeniden etkinleştirme özgün yedeği ezmemeli
        assert_eq!(get_str(&shell_key(&r, "Directory"), None).as_deref(), Some("NoxPath"));
        disable(&r).unwrap();
        assert_eq!(get_str(&shell_key(&r, "Directory"), None).as_deref(), Some("open"));
        assert_eq!(get_str(&shell_key(&r, "Drive"), None), None);
    }

    #[test]
    fn user_changed_default_is_left_alone() {
        let (r, _g) = root("c");
        let e = exe();
        enable(&r, &e).unwrap();
        set_str(&shell_key(&r, "Drive"), None, "mytool").unwrap();
        assert_eq!(status(&r, &e), Status::Partial);
        disable(&r).unwrap();
        assert_eq!(get_str(&shell_key(&r, "Drive"), None).as_deref(), Some("mytool"));
        assert!(!key_exists(&verb_key(&r, "Drive")));
    }

    #[test]
    fn foreign_verb_is_not_overwritten_and_not_deleted() {
        let (r, _g) = root("d");
        let e = exe();
        set_str(&format!("{}\\command", verb_key(&r, "Directory")), None, "foreign.exe").unwrap();
        assert!(enable(&r, &e).is_err());
        assert!(disable(&r).is_err());
        assert_eq!(get_str(&format!("{}\\command", verb_key(&r, "Directory")), None).as_deref(), Some("foreign.exe"));
    }

    #[test]
    fn existing_pc_class_content_survives_disable() {
        let (r, _g) = root("g");
        let e = exe();
        // Kullanıcının/Windows'un kendi alt anahtarı varsa üst anahtarlar silinmez.
        set_str(&format!("{}\\CLSID\\{PC_CLSID}\\shell\\Baska\\command", r.classes), None, "x.exe").unwrap();
        enable(&r, &e).unwrap();
        disable(&r).unwrap();
        assert!(key_exists(&format!("{}\\CLSID\\{PC_CLSID}\\shell\\Baska", r.classes)));
        assert!(!key_exists(&pc_verb_key(&r)));
    }

    #[test]
    fn restore_if_ours_only_touches_matching_exe() {
        let (r, _g) = root("h");
        let e = exe();
        enable(&r, &e).unwrap();
        assert_eq!(restore_if_ours(&r, Path::new("C:\\baska\\yer.exe")), Ok(false));
        assert_eq!(status(&r, &e), Status::On);
        assert_eq!(restore_if_ours(&r, &e), Ok(true));
        assert_eq!(status(&r, &e), Status::Off);
        assert_eq!(restore_if_ours(&r, &e), Ok(false));
    }

    #[test]
    fn legacy_migration_restores_old_state_and_enables_new() {
        let (new, _g) = root("m1");
        let base = format!("Software\\NoxPathUnitTest\\{}_m1", std::process::id());
        let legacy = Root { classes: format!("{base}\\LegacyClasses"), backup: format!("{base}\\LegacyIntegration"), verb: "FastExplorer".into() };
        let e = exe();
        // Eski kurulum: önceden "open" varsayılanı olan sınıf, eski adla etkin.
        set_str(&shell_key(&legacy, "Directory"), None, "open").unwrap();
        enable(&legacy, &e).unwrap();
        assert!(legacy_present(&legacy));
        // Yeni kök, eski kökle aynı sınıf ağacını paylaşsaydı önceki değer "open" olarak yedeklenmeliydi: ortak ağaç simülasyonu.
        let shared = Root { classes: legacy.classes.clone(), backup: new.backup.clone(), verb: "NoxPath".into() };
        migrate_legacy(&legacy, &shared, &e).unwrap();
        assert!(!legacy_present(&legacy));
        assert!(!key_exists(&verb_key(&legacy, "Directory")));
        assert_eq!(status(&shared, &e), Status::On);
        assert_eq!(get_str(&shell_key(&shared, "Directory"), None).as_deref(), Some("NoxPath"));
        disable(&shared).unwrap();
        assert_eq!(get_str(&shell_key(&shared, "Directory"), None).as_deref(), Some("open"), "özgün değer korunmalı");
    }

    #[test]
    fn moved_exe_is_reported_stale() {
        let (r, _g) = root("e");
        let e = exe();
        enable(&r, &e).unwrap();
        assert_eq!(status(&r, Path::new("C:\\baska\\yer.exe")), Status::Stale);
        disable(&r).unwrap();
    }

    #[test]
    fn nothing_outside_test_root_is_touched() {
        let (r, _g) = root("f");
        let before = key_exists("Software\\Classes\\Directory\\shell\\NoxPath");
        enable(&r, &exe()).unwrap();
        assert_eq!(key_exists("Software\\Classes\\Directory\\shell\\NoxPath"), before);
        disable(&r).unwrap();
    }
}
