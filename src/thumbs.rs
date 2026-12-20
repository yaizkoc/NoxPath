//! Küçük resim önizlemeleri: arka planda çözülür, bellek bütçesi aşılınca en eski kullanılan atılır.
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

const MAX_FILE: u64 = 40 * 1024 * 1024;
const BUDGET: usize = 48 * 1024 * 1024; // doku baytı üst sınırı
const SIDE: u32 = 160;

pub fn is_image(name: &str) -> bool {
    matches!(name.rsplit('.').next().map(|e| e.to_ascii_lowercase()).as_deref(), Some("png" | "jpg" | "jpeg" | "gif" | "bmp"))
}

struct Item {
    tex: Option<TextureHandle>,
    bytes: usize,
    used: u64,
}

pub struct Thumbs {
    req: Sender<PathBuf>,
    res: Receiver<(PathBuf, Option<ColorImage>)>,
    items: HashMap<PathBuf, Item>,
    pending: HashSet<PathBuf>,
    bytes: usize,
    tick: u64,
}

impl Thumbs {
    pub fn new(ctx: &Context) -> Self {
        let (req, rq) = channel::<PathBuf>();
        let (rs, res) = channel();
        let cx = ctx.clone();
        std::thread::spawn(move || {
            for p in rq {
                let img = decode(&p);
                if rs.send((p, img)).is_err() {
                    break;
                }
                cx.request_repaint();
            }
        });
        Thumbs { req, res, items: HashMap::new(), pending: HashSet::new(), bytes: 0, tick: 0 }
    }

    pub fn get(&mut self, ctx: &Context, path: &Path) -> Option<&TextureHandle> {
        self.tick += 1;
        while let Ok((p, img)) = self.res.try_recv() {
            self.pending.remove(&p);
            let (tex, bytes) = match img {
                Some(i) => {
                    let b = i.width() * i.height() * 4;
                    (Some(ctx.load_texture("thumb", i, TextureOptions::LINEAR)), b)
                }
                None => (None, 0),
            };
            self.bytes += bytes;
            self.items.insert(p, Item { tex, bytes, used: self.tick });
            self.evict();
        }
        if !self.items.contains_key(path) && self.pending.len() < 64 && self.pending.insert(path.to_path_buf()) {
            let _ = self.req.send(path.to_path_buf());
        }
        let t = self.tick;
        self.items.get_mut(path).and_then(|i| {
            i.used = t;
            i.tex.as_ref()
        })
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.bytes = 0;
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    fn evict(&mut self) {
        while self.bytes > BUDGET {
            let Some(k) = self.items.iter().min_by_key(|(_, i)| i.used).map(|(k, _)| k.clone()) else { break };
            if let Some(i) = self.items.remove(&k) {
                self.bytes -= i.bytes;
            }
        }
    }
}

fn decode(p: &Path) -> Option<ColorImage> {
    let md = std::fs::metadata(p).ok()?;
    if !md.is_file() || md.len() > MAX_FILE {
        return None;
    }
    let mut r = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?;
    let mut lim = image::Limits::default();
    lim.max_alloc = Some(256 * 1024 * 1024); // sıkıştırma bombası koruması
    r.limits(lim);
    let img = r.decode().ok()?.thumbnail(SIDE, SIDE).to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_small_png_and_rejects_garbage() {
        let d = std::env::temp_dir().join(format!("fe_thumb_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let ok = d.join("a.png");
        image::RgbaImage::from_pixel(400, 200, image::Rgba([1, 2, 3, 255])).save(&ok).unwrap();
        let t = decode(&ok).unwrap();
        assert_eq!(t.resolution(), [160, 80]);
        let bad = d.join("b.png");
        std::fs::write(&bad, b"bu bir png degil").unwrap();
        assert!(decode(&bad).is_none());
        assert!(is_image("X.JPG") && !is_image("x.txt"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
