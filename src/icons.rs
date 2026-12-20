//! Windows kabuk simgeleri: ayrı iş parçacığında yüklenir, uzantı bazında önbelleğe alınır.
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::os::windows::ffi::OsStrExt;
use std::sync::mpsc::{Receiver, Sender, channel};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows_sys::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SYSICONINDEX, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW, SHGetImageList};
use windows_sys::Win32::UI::WindowsAndMessaging::{DI_NORMAL, DestroyIcon, DrawIconEx};

/// Doku boyutu. Kabuktan 256 px (jumbo) simge alınır, bu boyuta kaliteli küçültülür.
const OUT: u32 = 96;
const SRC: i32 = 256;
const IID_IIMAGELIST: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x46eb5926_582e_4017_9fdf_e8998daa0950);

pub struct Icons {
    req: Sender<String>,
    res: Receiver<(String, Option<ColorImage>)>,
    tex: HashMap<String, Option<TextureHandle>>,
    pending: HashSet<String>,
}

impl Icons {
    pub fn new(ctx: &Context) -> Self {
        let (req, rq) = channel::<String>();
        let (rs, res) = channel();
        let cx = ctx.clone();
        std::thread::spawn(move || {
            unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
            for key in rq {
                let img = load(&key);
                if rs.send((key, img)).is_err() {
                    break;
                }
                cx.request_repaint();
            }
        });
        Icons { req, res, tex: HashMap::new(), pending: HashSet::new() }
    }

    /// Anahtar: "d" klasör, "e:txt" uzantı, "p:C:\\" gerçek yol (sürücüler).
    pub fn get(&mut self, ctx: &Context, key: &str) -> Option<&TextureHandle> {
        while let Ok((k, img)) = self.res.try_recv() {
            self.pending.remove(&k);
            let t = img.map(|i| ctx.load_texture(format!("icon-{k}"), i, TextureOptions { mipmap_mode: Some(eframe::egui::TextureFilter::Linear), ..TextureOptions::LINEAR }));
            self.tex.insert(k, t);
        }
        if self.tex.len() > 400 {
            self.tex.clear(); // bellek üst sınırı: simgeler istenince yeniden yüklenir
        }
        if !self.tex.contains_key(key) && self.pending.insert(key.to_string()) {
            let _ = self.req.send(key.to_string());
        }
        self.tex.get(key).and_then(|t| t.as_ref())
    }
}

pub fn key_for(name: &str, dir: bool) -> String {
    if dir {
        return "d".into();
    }
    let file = name.rsplit(['\\', '/']).next().unwrap_or(name);
    match file.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !e.is_empty() && e.len() <= 12 => format!("e:{}", e.to_ascii_lowercase()),
        _ => "e:".into(),
    }
}

fn load(key: &str) -> Option<ColorImage> {
    let (name, attrs, flags) = if key == "d" {
        ("folder".to_string(), FILE_ATTRIBUTE_DIRECTORY, SHGFI_USEFILEATTRIBUTES)
    } else if let Some(p) = key.strip_prefix("p:") {
        (p.to_string(), 0, 0)
    } else {
        (format!("file.{}", key.trim_start_matches("e:")), FILE_ATTRIBUTE_NORMAL, SHGFI_USEFILEATTRIBUTES)
    };
    let w: Vec<u16> = std::ffi::OsStr::new(&name).encode_wide().chain(Some(0)).collect();
    let mut info: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let r = unsafe {
        SHGetFileInfoW(w.as_ptr(), attrs, &mut info, std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON | SHGFI_SYSICONINDEX | flags)
    };
    if r == 0 || info.hIcon.is_null() {
        return None;
    }
    // Önce 256 px jumbo simge; olmazsa 32 px büyük simge.
    let jumbo = unsafe { jumbo_icon(info.iIcon) };
    let (icon, src) = match jumbo {
        Some(h) => (h, SRC),
        None => (info.hIcon, 32),
    };
    let img = unsafe { render(icon, src) };
    unsafe {
        DestroyIcon(info.hIcon);
        if let Some(h) = jumbo {
            DestroyIcon(h);
        }
    }
    img
}

/// Sistem simge listesinden 256 px simge (IImageList::GetIcon, vtable 10).
unsafe fn jumbo_icon(index: i32) -> Option<windows_sys::Win32::UI::WindowsAndMessaging::HICON> {
    unsafe {
        let mut il: *mut std::ffi::c_void = std::ptr::null_mut();
        if SHGetImageList(4, &IID_IIMAGELIST, &mut il) != 0 || il.is_null() {
            return None;
        }
        let vt = *(il as *const *const usize);
        let get: unsafe extern "system" fn(*mut std::ffi::c_void, i32, u32, *mut windows_sys::Win32::UI::WindowsAndMessaging::HICON) -> i32 = std::mem::transmute(*vt.add(10));
        let release: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32 = std::mem::transmute(*vt.add(2));
        let mut h = std::ptr::null_mut();
        let hr = get(il, index, 1 /* ILD_TRANSPARENT */, &mut h);
        release(il);
        (hr == 0 && !h.is_null()).then_some(h)
    }
}

unsafe fn render(icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON, sz: i32) -> Option<ColorImage> {
    #[allow(non_snake_case)]
    let SZ = sz;
    unsafe {
        let hdc = CreateCompatibleDC(std::ptr::null_mut());
        if hdc.is_null() {
            return None;
        }
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = SZ;
        bi.bmiHeader.biHeight = -SZ;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(hdc);
            return None;
        }
        let old = SelectObject(hdc, bmp);
        std::ptr::write_bytes(bits as *mut u8, 0, (SZ * SZ * 4) as usize);
        DrawIconEx(hdc, 0, 0, icon, SZ, SZ, 0, std::ptr::null_mut(), DI_NORMAL);
        let px = std::slice::from_raw_parts(bits as *const u8, (SZ * SZ * 4) as usize).to_vec();
        SelectObject(hdc, old);
        DeleteObject(bmp);
        DeleteDC(hdc);
        let any_alpha = px.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
        let mut rgba = Vec::with_capacity(px.len());
        for p in px.as_chunks::<4>().0 {
            let a = if any_alpha { p[3] } else if p[0] | p[1] | p[2] != 0 { 255 } else { 0 };
            rgba.extend_from_slice(&[p[2], p[1], p[0], a]); // BGRA -> RGBA (önceden çarpılmış)
        }
        if SZ as u32 == OUT {
            return Some(ColorImage::from_rgba_premultiplied([SZ as usize, SZ as usize], &rgba));
        }
        // Kaliteli küçültme (önceden çarpılmış veri üzerinde üçgen filtre).
        let src = image::RgbaImage::from_raw(SZ as u32, SZ as u32, rgba)?;
        let out = image::imageops::resize(&src, OUT, OUT, image::imageops::FilterType::CatmullRom);
        Some(ColorImage::from_rgba_premultiplied([OUT as usize; 2], out.as_raw()))
    }
}
