//! Kaynak denetimi: kalıcı silme API'lerinin yalnızca izinli yerlerde kullanıldığını doğrular.
use std::fs;

fn prod_src(name: &str) -> String {
    let s = fs::read_to_string(format!("{}/src/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    s.split("#[cfg(test)]").next().unwrap().to_string()
}

#[test]
fn no_recursive_or_permanent_delete_in_production_code() {
    for f in fs::read_dir(format!("{}/src", env!("CARGO_MANIFEST_DIR"))).unwrap().flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if !n.ends_with(".rs") || n == "testkit.rs" {
            continue;
        }
        let s = prod_src(&n);
        for bad in ["remove_dir_all", "DeleteFileW", "RemoveDirectoryW", "FOF_NO_UI", "FOF_NOCONFIRMATION", "SHFileOperationW", "FO_DELETE"] {
            assert!(!s.contains(bad), "{n}: yasak API {bad}");
        }
        if n != "ops.rs" {
            assert!(!s.contains("remove_file(") && !s.contains("remove_dir("), "{n}: doğrudan silme");
        }
    }
    let w = prod_src("winapi.rs");
    for must in ["FOFX_RECYCLE", "TSF_RECYCLE", "E_ABORT", "recycle_precheck(p)", "in_bin"] {
        assert!(w.contains(must), "winapi.rs: {must} eksik");
    }
    // Silme yalnızca IFileOperation::DeleteItem (vtable 18) ile; başka silme çağrısı yok.
    assert_eq!(w.matches("vcall(op, 18)").count(), 1);
}

#[test]
fn ops_delete_calls_are_only_rollback_of_own_creations() {
    let s = prod_src("ops.rs");
    assert_eq!(s.matches("fs::remove_file(").count(), 2, "yalnızca kendi .fe-part dosyası ve rollback");
    assert_eq!(s.matches("fs::remove_dir(").count(), 1, "yalnızca rollback (boş klasör)");
}

#[test]
fn test_env_vars_only_behind_testkit_feature() {
    let a = prod_src("app.rs");
    for env in ["var_os(\"FE_PROBE_OUT\")", "var(\"FE_DEMO\")"] {
        let i = a.find(env).unwrap();
        assert!(a[..i].rsplit("\n").take(8).any(|l| l.contains("cfg!(feature = \"testkit\")")), "{env} testkit özelliğine bağlı değil");
    }
}

/// Varsayılan klasör yöneticisi entegrasyonu yalnızca HKCU'ya yazar; sistem bileşenlerine dokunmaz.
#[test]
fn integration_touches_only_hkcu_and_own_keys() {
    let src = std::fs::read_to_string("src/integration.rs").unwrap();
    let prod: String = src.split("#[cfg(test)]").next().unwrap().lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    for bad in ["HKEY_LOCAL_MACHINE", "HKEY_CLASSES_ROOT", "HKEY_USERS", "explorer.exe", "Defender", "UserChoice", "Winlogon", "RegSetKeyValueW"] {
        assert!(!prod.contains(bad), "integration.rs yasaklı ifade içeriyor: {bad}");
    }
    assert!(prod.contains("HKEY_CURRENT_USER"));
    // Gerçek yola yazma yalnızca testkit dışı derlemede; testkit derlemesi test köküne yönlenir.
    assert!(prod.contains("cfg!(feature = \"testkit\")"));
    // Yalnızca Directory ve Drive sınıfları; dosya uzantısı anahtarı yok.
    assert!(prod.contains("[\"Directory\", \"Drive\"]"));
    // Etkinleştirme yalnızca onay penceresinden çağrılır.
    let app = std::fs::read_to_string("src/app.rs").unwrap();
    assert_eq!(app.matches("integration::enable(").count(), 1);
    let ui = std::fs::read_to_string("src/ui.rs").unwrap();
    assert_eq!(ui.matches("integration::enable(").count(), 0);
}
