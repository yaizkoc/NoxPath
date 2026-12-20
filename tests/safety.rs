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
