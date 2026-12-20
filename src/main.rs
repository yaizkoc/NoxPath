#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use fastexplorer::app::{App, Probe};
use std::path::PathBuf;
use std::time::Instant;

fn main() -> eframe::Result {
    // Çökme günlüğü: release'de panic=abort olduğu için sebep başka türlü görünmez.
    std::panic::set_hook(Box::new(|info| {
        if let Some(d) = std::env::var_os("LOCALAPPDATA") {
            let dir = std::path::PathBuf::from(d).join("FastExplorer");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("crash.log"), format!("{info}\n{}", std::backtrace::Backtrace::force_capture()));
        }
    }));
    // Kaldırıcı çağrısı: arayüz açmadan, yalnızca bu exe'ye ait entegrasyonu geri alır.
    if std::env::args_os().any(|a| a == "--restore-integration") {
        let exe = std::env::current_exe().unwrap_or_default();
        let _ = fastexplorer::integration::restore_if_ours(&fastexplorer::integration::Root::live(), &exe);
        return Ok(());
    }
    let start = Instant::now();
    let probe = Probe::from_env(start);
    // Komut satırı: FastExplorer.exe [klasör|dosya]... (tırnak kalıntıları temizlenir)
    let args: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(|a| {
            let s = a.to_string_lossy().trim_matches('"').to_string();
            // `"C:\"` komut satırında `C:"` olarak ayrışır; "C:" geçerli dizin demektir, kök yapılır.
            PathBuf::from(if s.len() == 2 && s.ends_with(':') { format!("{s}\\") } else { s })
        })
        .filter(|p| !p.as_os_str().is_empty() && (p.as_os_str() == "--computer" || !p.to_string_lossy().starts_with("--")))
        .collect();
    // Cam efekti: pencere saydam oluşturulmalı; yalnızca ayar açık ve Windows 11 (22621+) ise.
    let glass = fastexplorer::config::Settings::load().glass && fastexplorer::winapi::mica_supported();
    fastexplorer::theme::set_transparent_window(glass);
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 780.0])
            .with_min_inner_size([760.0, 460.0])
            .with_title("FastExplorer")
            .with_icon(app_icon())
            .with_decorations(false) // kendi başlık çubuğumuzu çiziyoruz
            .with_transparent(glass),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let r = eframe::run_native("FastExplorer", opts, Box::new(move |cc| Ok(Box::new(App::new(cc, probe, args)))));
    if let Err(e) = &r {
        // GUI alt sistemi olduğundan hata aksi halde sessiz kalırdı (ör. OpenGL 2.0+ sürücüsü yok).
        let msg: Vec<u16> = format!("FastExplorer başlatılamadı.\n\n{e}\n\nGrafik sürücünüzün OpenGL desteğini kontrol edin.\0").encode_utf16().collect();
        let title: Vec<u16> = "FastExplorer\0".encode_utf16().collect();
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(), msg.as_ptr(), title.as_ptr(), 0x10) };
    }
    r
}

/// Pencere simgesi (görev çubuğu ve Alt+Tab için çalışma zamanı kopyası; EXE kaynağındaki ICO ile aynı çizim).
fn app_icon() -> std::sync::Arc<eframe::egui::IconData> {
    let img = image::load_from_memory(include_bytes!("../assets/icon256.png")).map(|i| i.to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    let (width, height) = img.dimensions();
    std::sync::Arc::new(eframe::egui::IconData { rgba: img.into_raw(), width, height })
}
