//! Tema: renkler, yazı tipleri (sistemin Segoe UI + Segoe Fluent Icons), simge kodları.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, TextStyle};
use std::sync::Arc;

static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static ANIM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_animations(on: bool) {
    ANIM.store(on, std::sync::atomic::Ordering::Relaxed);
}

static TRANSPARENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Pencere saydam oluşturuldu mu (cam efektinin ön koşulu).
pub fn set_transparent_window(on: bool) {
    TRANSPARENT.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn transparent_window() -> bool {
    TRANSPARENT.load(std::sync::atomic::Ordering::Relaxed)
}

static GLASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Cam efekti açıkken ana yüzeyler yarı saydamdır (pencere saydam oluşturulmuşsa).
pub fn set_glass(on: bool) {
    GLASS.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn glass(c: Color32) -> Color32 {
    if GLASS.load(std::sync::atomic::Ordering::Relaxed) { c.gamma_multiply(0.74) } else { c }
}

pub fn set_light(l: bool) {
    LIGHT.store(l, std::sync::atomic::Ordering::Relaxed);
}

pub fn is_light() -> bool {
    LIGHT.load(std::sync::atomic::Ordering::Relaxed)
}

/// Çalışma anında değişen palet: açık/koyu tema renk işlevleri.
#[allow(non_snake_case)]
mod pal {
    use super::*;
    pub fn BG() -> Color32 {
        let c = if is_light() { Color32::from_rgb(247, 248, 251) } else { Color32::from_rgb(13, 13, 14) };
        glass(c)
    }
    pub fn PANEL() -> Color32 {
        let c = if is_light() { Color32::from_rgb(239, 241, 246) } else { Color32::from_rgb(18, 18, 20) };
        glass(c)
    }
    pub fn SURFACE() -> Color32 {
        if is_light() { Color32::from_rgb(255, 255, 255) } else { Color32::from_rgb(28, 28, 31) }
    }
    pub fn HOVER() -> Color32 {
        if is_light() { Color32::from_rgb(228, 233, 242) } else { Color32::from_rgb(38, 38, 42) }
    }
    pub fn SELECT_INACTIVE() -> Color32 {
        if is_light() { Color32::from_rgb(230, 231, 234) } else { Color32::from_rgb(35, 35, 38) }
    }
    pub fn SELECT() -> Color32 {
        if is_light() { Color32::from_rgb(214, 216, 221) } else { Color32::from_rgb(52, 52, 57) }
    }
    pub fn ACCENT() -> Color32 {
        if is_light() { Color32::from_rgb(70, 74, 84) } else { Color32::from_rgb(196, 198, 204) }
    }
    pub fn TXT_DIM() -> Color32 {
        if is_light() { Color32::from_rgb(98, 106, 120) } else { Color32::from_rgb(136, 137, 143) }
    }
    pub fn TXT() -> Color32 {
        if is_light() { Color32::from_rgb(26, 29, 36) } else { Color32::from_rgb(232, 232, 234) }
    }
    pub fn BORDER() -> Color32 {
        if is_light() { Color32::from_rgb(215, 220, 229) } else { Color32::from_rgb(34, 34, 37) }
    }
    pub fn WARN() -> Color32 {
        if is_light() { Color32::from_rgb(200, 45, 45) } else { Color32::from_rgb(255, 120, 120) }
    }
    pub fn FOLDER() -> Color32 {
        if is_light() { Color32::from_rgb(222, 165, 35) } else { Color32::from_rgb(240, 196, 92) }
    }
}
#[allow(unused_imports)]
pub use pal::*;

/// Segoe Fluent Icons kod noktaları.
pub mod ic {
    pub const BACK: &str = "\u{E72B}";
    pub const FWD: &str = "\u{E72A}";
    pub const UP: &str = "\u{E74A}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const HOME: &str = "\u{E80F}";
    pub const FOLDER: &str = "\u{E8B7}";
    pub const NEW_FOLDER: &str = "\u{E8F4}";
    pub const COPY: &str = "\u{E8C8}";
    pub const CUT: &str = "\u{E8C6}";
    pub const PASTE: &str = "\u{E77F}";
    pub const RENAME: &str = "\u{E8AC}";
    pub const SEARCH: &str = "\u{E721}";
    pub const CHEV_R: &str = "\u{E76C}";
    pub const CHEV_D: &str = "\u{E70D}";
    pub const ADD: &str = "\u{E710}";
    pub const CLOSE: &str = "\u{E711}";
    pub const PIN: &str = "\u{E718}";
    pub const STAR: &str = "\u{E734}";
    pub const STAR_FILL: &str = "\u{E735}";
    pub const CLOCK: &str = "\u{E121}";
    pub const PC: &str = "\u{E7F8}";
    pub const DRIVE: &str = "\u{EDA2}";
    pub const DOC: &str = "\u{E8A5}";
    pub const MENU: &str = "\u{E700}";
    pub const OPEN_NEW: &str = "\u{E8A7}";
    pub const INFO: &str = "\u{E946}";
    pub const WIN_MIN: &str = "\u{E921}";
    pub const WIN_MAX: &str = "\u{E922}";
    pub const WIN_RESTORE: &str = "\u{E923}";
    pub const WIN_CLOSE: &str = "\u{E8BB}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const DELETE: &str = "\u{E74D}";
    pub const PAUSE: &str = "\u{E769}";
    pub const PLAY: &str = "\u{E768}";
}

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

fn load(path: &str) -> Option<Arc<FontData>> {
    std::fs::read(path).ok().map(|b| Arc::new(FontData::from_owned(b)))
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Some(d) = load("C:\\Windows\\Fonts\\segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), d);
        fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "segoe".into());
    }
    if let Some(d) = load("C:\\Windows\\Fonts\\seguisym.ttf") {
        fonts.font_data.insert("segsym".into(), d);
        fonts.families.get_mut(&FontFamily::Proportional).unwrap().push("segsym".into());
    }
    let icons = load("C:\\Windows\\Fonts\\SegoeIcons.ttf").or_else(|| load("C:\\Windows\\Fonts\\segmdl2.ttf"));
    let mut icon_list = vec![];
    if let Some(d) = icons {
        fonts.font_data.insert("icons".into(), d);
        icon_list.push("icons".to_string());
    }
    fonts.families.insert(FontFamily::Name("icons".into()), icon_list);
    ctx.set_fonts(fonts);
    apply_style(ctx);
}

/// Stili geçerli palete göre (yeniden) uygular; tema değişince çağrılır.
pub fn apply_style(ctx: &egui::Context) {
    // egui'nin kendi sistem teması izlemesi kapalı: koyu/açık seçimini biz yönetiriz.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals(if is_light() { egui::Visuals::light() } else { egui::Visuals::dark() });
    ctx.all_styles_mut(|s| {
        use TextStyle::*;
        s.text_styles.insert(Body, FontId::proportional(15.0));
        s.text_styles.insert(Button, FontId::proportional(15.0));
        s.text_styles.insert(Small, FontId::proportional(12.5));
        s.text_styles.insert(Heading, FontId::proportional(21.0));
        s.text_styles.insert(Monospace, FontId::monospace(13.5));
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        let v = &mut s.visuals;
        v.panel_fill = PANEL();
        v.window_fill = SURFACE();
        v.extreme_bg_color = BG();
        v.faint_bg_color = Color32::from_rgb(28, 31, 38);
        v.override_text_color = Some(TXT());
        v.selection.bg_fill = SELECT();
        v.selection.stroke = egui::Stroke::new(1.0, ACCENT());
        v.window_stroke = egui::Stroke::new(1.0, BORDER());
        v.window_corner_radius = 12.0.into();
        v.menu_corner_radius = 10.0.into();
        let sh = egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(if is_light() { 50 } else { 120 }) };
        v.window_shadow = sh;
        v.popup_shadow = sh;
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.window_margin = egui::Margin::same(16);
        s.animation_time = if ANIM.load(std::sync::atomic::Ordering::Relaxed) { 0.14 } else { 0.0 };
        let r = egui::CornerRadius::same(8);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive] {
            w.corner_radius = r;
        }
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.bg_fill = SURFACE();
        v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        v.widgets.hovered.weak_bg_fill = HOVER();
        v.widgets.hovered.bg_fill = HOVER();
        v.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        v.widgets.active.weak_bg_fill = SELECT();
        v.widgets.active.bg_fill = SELECT();
        v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BORDER());
    });
}
