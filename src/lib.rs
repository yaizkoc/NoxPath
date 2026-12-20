#![allow(clippy::type_complexity, clippy::needless_range_loop, clippy::join_absolute_paths, clippy::unnecessary_to_owned)]
pub mod app;
pub mod config;
pub mod dnd;
pub mod fsx;
pub mod icons;
pub mod integration;
pub mod ops;
pub mod preview;
pub mod sys;
pub mod theme;
pub mod ui;
#[cfg(feature = "testkit")]
pub mod testkit;
/// Normal derlemede boş taslak: olay enjeksiyonu kodu hiç derlenmez.
#[cfg(not(feature = "testkit"))]
pub mod testkit {
    #[inline(always)]
    pub fn hot(_name: impl Into<String>, _rect: eframe::egui::Rect, _enabled: bool) {}
}
pub mod winapi;
pub mod thumbs;
pub mod watch;
