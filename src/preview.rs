//! Önizleme: görüntü (küçültülmüş) ve metin, arka planda yüklenir.
use eframe::egui::ColorImage;
use std::io::Read;
use std::path::{Path, PathBuf};

pub enum Content {
    Image(ColorImage, (u32, u32)),
    Text(String),
    None,
}

pub struct Result {
    pub path: PathBuf,
    pub content: Content,
}

const MAX_IMG_BYTES: u64 = 40 * 1024 * 1024;
const MAX_DIM: u32 = 1024;

pub fn load(path: &Path) -> Content {
    let Ok(md) = std::fs::metadata(path) else { return Content::None };
    if !md.is_file() {
        return Content::None;
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "bmp") && md.len() <= MAX_IMG_BYTES {
        if let Ok(img) = image::open(path) {
            let (w, h) = (img.width(), img.height());
            let img = if w.max(h) > MAX_DIM { img.thumbnail(MAX_DIM, MAX_DIM) } else { img };
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            return Content::Image(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), (w, h));
        }
        return Content::None;
    }
    // Metin: ilk 64 KB, NUL içermiyorsa ve UTF-8 ise.
    let mut buf = vec![0u8; 64 * 1024];
    let Ok(mut f) = std::fs::File::open(path) else { return Content::None };
    let n = f.read(&mut buf).unwrap_or(0);
    buf.truncate(n);
    if n == 0 || buf.contains(&0) {
        return Content::None;
    }
    // UTF-8 değilse (ör. ikili) bozuk karakter oranı yüksektir; basit sezgi.
    let t = String::from_utf8_lossy(&buf).into_owned();
    if t.matches('\u{FFFD}').count() * 20 > t.len() { Content::None } else { Content::Text(t) }
}
