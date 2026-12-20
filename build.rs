// Uygulama ikonunu EXE kaynağına gömer (Windows Gezgini, görev çubuğu, Başlat ve kısayollar bu kaynağı kullanır).
fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/fastexplorer.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/app.rc", embed_resource::NONE).manifest_required().unwrap();
    }
}
