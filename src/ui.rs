//! Çizim: araç çubuğu, kenar çubuğu, paneller, görünümler, bağlam menüleri.
use std::time::Instant;
use crate::app::*;
use crate::fsx::{self, SortCol};
use crate::icons::{self, Icons};
use crate::ops::{self, Kind};
use crate::sys;
use crate::theme::{self, ic, *};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Id, Key, Margin, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2};
use std::path::{Path, PathBuf};

const ROW_H: f32 = 28.0;

#[allow(deprecated)]
fn hid(s: impl std::hash::Hash + std::fmt::Debug) -> Id {
    Id::new(s)
}
const UV: Rect = Rect { min: Pos2::new(0.0, 0.0), max: Pos2::new(1.0, 1.0) };

/// Panel çizerken `App`'in tab dışı alanlarını ayrık ödünç alır.
pub struct Shared<'a> {
    pub icons: &'a mut Icons,
    pub actions: &'a mut Vec<Action>,
    pub drag: &'a mut Option<(usize, Vec<PathBuf>)>,
    pub drop_target: &'a mut Option<PathBuf>,
    pub clipboard: Option<&'a (Kind, Vec<PathBuf>)>,
    pub can_paste: bool,
    pub thumbs: &'a mut crate::thumbs::Thumbs,
    pub icon_scale: u8,
    pub thumbs_on: bool,
    pub hide_recents: bool,
    pub favs: &'a [PathBuf],
    pub dual: bool,
    pub pi: usize,
    pub focused: bool,
}

/// Hafif geçiş: 0..1 değeri 140 ms'de hedefe yaklaşır. Hedefe varınca yeniden çizim istemez (boşta CPU 0).
fn anim(ui: &Ui, id: Id, on: bool) -> f32 {
    ui.ctx().animate_bool_with_time(id, on, 0.14)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
    )
}

/// Menü satırı: 32 px yükseklik, yuvarlak hover, sol simge, sağda kısayol. Tıklanınca menüyü kapatır.
fn mi(ui: &mut Ui, glyph: &str, label: &str, shortcut: &str, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(240.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    crate::testkit::hot(format!("menu:{label}"), rect, enabled);
    let t = anim(ui, resp.id.with("h"), resp.hovered() && enabled);
    let p = ui.painter();
    p.rect_filled(rect.shrink2(vec2(3.0, 1.0)), 6.0, HOVER().gamma_multiply(t));
    let dim = if enabled { 1.0 } else { 0.4 };
    p.text(Pos2::new(rect.left() + 18.0, rect.center().y), Align2::CENTER_CENTER, glyph, icon_font(13.0), mix(TXT_DIM(), TXT(), t).gamma_multiply(dim));
    p.text(Pos2::new(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(13.5), TXT().gamma_multiply(dim));
    if !shortcut.is_empty() {
        p.text(Pos2::new(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, shortcut, FontId::proportional(11.5), TXT_DIM().gamma_multiply(dim));
    }
    if resp.clicked() && enabled {
        ui.close();
        return true;
    }
    false
}

fn focus_ring(ui: &Ui, rect: Rect, r: f32, resp: &Response) {
    if resp.has_focus() {
        ui.painter().rect_stroke(rect, r, Stroke::new(1.5, ACCENT()), StrokeKind::Outside);
    }
}

fn icon_btn(ui: &mut Ui, glyph: &str, tip: &str, enabled: bool, active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    crate::testkit::hot(tip, rect, enabled);
    let h = anim(ui, resp.id.with("h"), resp.hovered() && enabled);
    let a = anim(ui, resp.id.with("a"), active);
    let pressed = enabled && resp.is_pointer_button_down_on();
    let p = ui.painter();
    p.rect_filled(rect, 8.0, HOVER().gamma_multiply(h));
    p.rect_filled(rect, 8.0, SELECT().gamma_multiply(a));
    if pressed {
        p.rect_filled(rect, 8.0, ACCENT().gamma_multiply(0.14));
    }
    let c = if !enabled { TXT_DIM().gamma_multiply(0.4) } else { mix(mix(TXT_DIM(), TXT(), h), ACCENT(), a) };
    p.text(rect.center(), Align2::CENTER_CENTER, glyph, icon_font(16.0), c);
    focus_ring(ui, rect, 8.0, &resp);
    resp.on_hover_text(tip).clicked() && enabled
}

fn pill(ui: &mut Ui, label: &str, active: bool, tip: &str) -> bool {
    let g = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(14.0), TXT());
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 28.0), Sense::click());
    crate::testkit::hot(label, rect, true);
    let h = anim(ui, resp.id.with("h"), resp.hovered());
    let a = anim(ui, resp.id.with("a"), active);
    let p = ui.painter();
    p.rect_filled(rect, 8.0, HOVER().gamma_multiply(h));
    p.rect_filled(rect, 8.0, SELECT().gamma_multiply(a));
    let col = mix(mix(TXT_DIM(), TXT(), h), ACCENT(), a);
    let g = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(14.0), col);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, col);
    focus_ring(ui, rect, 8.0, &resp);
    resp.on_hover_text(tip).clicked()
}

/// Çizimle yapılan basit simgeler (yazı tipinde anlamı kesin glif olmayanlar için).
fn shape_btn(ui: &mut Ui, kind: u8, active: bool, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    crate::testkit::hot(tip, rect, true);
    let h = anim(ui, resp.id.with("h"), resp.hovered());
    let a = anim(ui, resp.id.with("a"), active);
    let p = ui.painter();
    p.rect_filled(rect, 8.0, HOVER().gamma_multiply(h));
    p.rect_filled(rect, 8.0, SELECT().gamma_multiply(a));
    let r = Rect::from_center_size(rect.center(), vec2(18.0, 14.0));
    let col = mix(mix(TXT_DIM(), TXT(), h), ACCENT(), a);
    let s = Stroke::new(1.6, col);
    p.rect_stroke(r, 3.0, s, StrokeKind::Inside);
    if kind == 0 {
        p.vline(r.center().x, r.y_range(), s); // çift panel
    } else {
        p.vline(r.right() - 6.0, r.y_range(), s); // önizleme paneli
    }
    focus_ring(ui, rect, 8.0, &resp);
    resp.on_hover_text(tip).clicked()
}

fn sep(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 20.0), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, BORDER()));
}

fn fmt_total(n: usize) -> String {
    format!("{n} öğe")
}

impl App {
    /// Başlık çubuğu: kenar çubuğu düğmesi, uygulama adı, dosya komutları, görünüm seçimi ve pencere düğmeleri.
    /// Boş alan pencereyi sürükler; çift tıklama büyütür/geri alır.
    pub fn toolbar(&mut self, root: &mut Ui, ctx: &egui::Context) {
        let f = self.focus.min(self.panes.len() - 1);
        let in_dir = self.tab(f).path().is_some();
        let has_sel = !self.tab(f).sel.is_empty();
        let one_sel = self.tab(f).sel.len() == 1;
        let can_paste = in_dir && (self.clipboard.is_some() || self.sys_clip);
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let mut acts: Vec<Action> = vec![];
        egui::Panel::top("toolbar").frame(egui::Frame::NONE.fill(PANEL()).inner_margin(Margin { left: 8, right: 0, top: 4, bottom: 4 })).show(root, |ui| {
            let full = ui.max_rect();
            let width = full.width();
            let drag = ui.interact(full, hid("titledrag"), Sense::click_and_drag());
            if drag.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if icon_btn(ui, ic::MENU, "Kenar çubuğu", true, self.sidebar_open) {
                    self.sidebar_open = !self.sidebar_open;
                }
                if width >= 1000.0 {
                    ui.add_space(6.0);
                    let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                    ui.painter().rect_filled(r, 6.0, ACCENT());
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, ic::FOLDER, icon_font(12.0), BG());
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("NoxPath").size(14.0).strong().color(TXT()));
                    ui.add_space(6.0);
                }
                sep(ui);
                if icon_btn(ui, ic::NEW_FOLDER, "Yeni klasör (Ctrl+Shift+N)", in_dir, false) {
                    acts.push(Action::NewFolder);
                }
                if icon_btn(ui, ic::CUT, "Kes (Ctrl+X)", has_sel, false) {
                    acts.push(Action::Cut);
                }
                if icon_btn(ui, ic::COPY, "Kopyala (Ctrl+C)", has_sel, false) {
                    acts.push(Action::Copy);
                }
                if icon_btn(ui, ic::PASTE, "Yapıştır (Ctrl+V)", can_paste, false) {
                    acts.push(Action::Paste);
                }
                if icon_btn(ui, ic::RENAME, "Yeniden adlandır (F2)", one_sel, false) {
                    acts.push(Action::StartRename);
                }
                if icon_btn(ui, ic::DELETE, "Geri Dönüşüm Kutusu'na gönder (Del)", has_sel && in_dir, false) {
                    acts.push(Action::Delete);
                }
                sep(ui);
                let vm = self.tab(f).view_mode;
                for (m, l, t) in [(ViewMode::Details, "Ayrıntılar", "Ayrıntılı liste"), (ViewMode::List, "Liste", "Kompakt liste"), (ViewMode::Icons, "Simgeler", "Büyük simgeler")] {
                    if pill(ui, l, vm == m, t) {
                        acts.push(Action::SetView(m));
                    }
                }
                sep(ui);
                if width >= 860.0 && pill(ui, "Gizli", self.show_hidden, "Gizli dosyaları göster") {
                    acts.push(Action::ToggleHidden);
                }
                if shape_btn(ui, 0, self.dual, "Çift panel") {
                    self.dual = !self.dual;
                }
                if shape_btn(ui, 1, self.preview_open, "Önizleme paneli (F3)") {
                    self.preview_open = !self.preview_open;
                }
                if self.dual && ui.available_width() > 330.0 {
                    if icon_btn(ui, ic::COPY, "Seçimi karşı panele kopyala", has_sel && in_dir, false) {
                        acts.push(Action::CopyToOther(Kind::Copy));
                    }
                    if icon_btn(ui, ic::FWD, "Seçimi karşı panele taşı", has_sel && in_dir, false) {
                        acts.push(Action::CopyToOther(Kind::Move));
                    }
                }
                // Pencere düğmeleri (sağa yaslı)
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (glyph, tip, kind) in [(ic::WIN_CLOSE, "Kapat", 2u8), (if maximized { ic::WIN_RESTORE } else { ic::WIN_MAX }, if maximized { "Önceki boyut" } else { "Ekranı kapla" }, 1), (ic::WIN_MIN, "Küçült", 0)] {
                        let (rect, resp) = ui.allocate_exact_size(vec2(44.0, 32.0), Sense::click());
                        crate::testkit::hot(tip, rect, true);
                        let h = anim(ui, resp.id.with("h"), resp.hovered());
                        let bg = if kind == 2 { Color32::from_rgb(220, 60, 70) } else { HOVER() };
                        ui.painter().rect_filled(rect.shrink2(vec2(0.0, 0.0)), 0.0, bg.gamma_multiply(h));
                        let col = if kind == 2 && h > 0.5 { Color32::WHITE } else { mix(TXT_DIM(), TXT(), h) };
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, icon_font(11.0), col);
                        if resp.on_hover_text(tip).clicked() {
                            ctx.send_viewport_cmd(match kind {
                                0 => egui::ViewportCommand::Minimized(true),
                                1 => egui::ViewportCommand::Maximized(!maximized),
                                _ => egui::ViewportCommand::Close,
                            });
                        }
                    }
                });
            });
            ui.painter().hline(full.x_range(), full.bottom() + 4.0, Stroke::new(1.0, BORDER()));
        });
        self.actions.extend(acts);
    }

    /// Pencere altındaki genel durum: dosya işi ilerlemesi, bildirim ve bellek.
    pub fn global_status(&mut self, root: &mut Ui) {
        egui::Panel::bottom("gstatus").frame(egui::Frame::NONE.fill(PANEL()).inner_margin(Margin::symmetric(12, 2))).show(root, |ui| {
            ui.horizontal(|ui| {
                if let Some(j) = &self.job {
                    use std::sync::atomic::Ordering::Relaxed;
                    let done = j.ctl.done.load(Relaxed);
                    let total = j.ctl.total.load(Relaxed).max(1);
                    let secs = j.started.elapsed().as_secs_f64().max(0.001);
                    let speed = done as f64 / secs;
                    let eta = if speed > 1.0 { (total.saturating_sub(done)) as f64 / speed } else { 0.0 };
                    ui.add(egui::ProgressBar::new((done as f32 / total as f32).min(1.0)).desired_width(150.0).text(format!("{}%", done * 100 / total)));
                    let paused = j.ctl.paused.load(Relaxed);
                    let cur = j.ctl.current.lock().map(|c| c.clone()).unwrap_or_default();
                    ui.label(egui::RichText::new(format!("{} · {}/{} · {}/sn · kalan {} · {}", j.label, fmt_bytes(done), fmt_bytes(total), fmt_bytes(speed as u64), fmt_eta(eta), cur)).color(ACCENT()).size(13.0));
                    if icon_btn(ui, if paused { ic::PLAY } else { ic::PAUSE }, if paused { "İşleme devam et" } else { "İşlemi duraklat" }, true, paused) {
                        j.ctl.paused.store(!paused, Relaxed);
                    }
                    if icon_btn(ui, ic::CLOSE, "İşlemi iptal et", true, false) {
                        j.ctl.cancel.store(true, Relaxed);
                    }
                } else if let Some((m, _, err)) = &self.toast {
                    ui.label(egui::RichText::new(m).color(if *err { WARN() } else { TXT_DIM() }).size(13.0));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_btn(ui, ic::SETTINGS, "Ayarlar", true, self.settings_open) {
                        self.settings_open = !self.settings_open;
                    }
                    if self.settings.show_stats {
                        ui.label(egui::RichText::new(format!("RAM {:.0} MB · kare {:.1} ms", self.mem.0, self.frame_ms)).color(TXT_DIM()).size(12.0));
                    }
                });
            });
        });
    }

    pub fn sidebar(&mut self, root: &mut Ui, ctx: &egui::Context) {
        enum R {
            Header(&'static str),
            Home,
            Quick(String, PathBuf),
            Fav(PathBuf),
            Computer,
            Node(PathBuf, usize, String, bool),
        }
        fn push(rows: &mut Vec<R>, tree: &Tree, p: &Path, depth: usize, label: String, drive: bool) {
            rows.push(R::Node(p.to_path_buf(), depth, label, drive));
            if tree.open.contains(p)
                && let Some(ch) = tree.children.get(p)
            {
                for c in ch {
                    let n = c.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    push(rows, tree, c, depth + 1, n, false);
                }
            }
        }
        let mut rows = vec![R::Home];
        if !self.favs.is_empty() {
            rows.push(R::Header("FAVORİLER"));
            rows.extend(self.favs.iter().map(|p| R::Fav(p.clone())));
        }
        rows.push(R::Header("HIZLI ERİŞİM"));
        rows.extend(self.quick.iter().map(|(n, p)| R::Quick(n.clone(), p.clone())));
        rows.push(R::Header("BİLGİSAYAR"));
        rows.push(R::Computer);
        if self.tree.computer_open {
            for d in &self.drives {
                push(&mut rows, &self.tree, &d.root, 1, d.root.display().to_string(), true);
            }
        }
        let f = self.focus.min(self.panes.len() - 1);
        let cur = self.tab(f).loc.clone();
        let mut toggles: Vec<PathBuf> = vec![];
        let mut acts: Vec<Action> = vec![];
        let mut toggle_computer = false;
        let App { icons, drag, drop_target, favs, .. } = self;
        egui::Panel::left("side")
            .default_size(250.0)
            .size_range(170.0..=520.0)
            .resizable(true)
            .frame(egui::Frame::NONE.fill(PANEL()).inner_margin(Margin::symmetric(6, 6)))
            .show(root, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 30.0, rows.len(), |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for i in range {
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                        let p = ui.painter();
                        // (etiket, simge-anahtarı, glif, yol, konum, derinlik, genişletilebilir/açık)
                        let (label, glyph, key, path, loc, depth, exp): (String, Option<&str>, Option<String>, Option<PathBuf>, Option<Loc>, usize, Option<bool>) = match &rows[i] {
                            R::Header(h) => {
                                p.text(rect.left_center() + vec2(10.0, 6.0), Align2::LEFT_CENTER, *h, FontId::proportional(11.5), TXT_DIM());
                                continue;
                            }
                            R::Home => ("Ana Sayfa".into(), Some(ic::HOME), None, None, Some(Loc::Home), 0, None),
                            R::Quick(n, pa) => (n.clone(), None, Some("d".into()), Some(pa.clone()), Some(Loc::Path(pa.clone())), 0, None),
                            R::Fav(pa) => (
                                pa.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| pa.display().to_string()),
                                Some(ic::STAR_FILL),
                                None,
                                Some(pa.clone()),
                                Some(Loc::Path(pa.clone())),
                                0,
                                None,
                            ),
                            R::Computer => ("Bu Bilgisayar".into(), Some(ic::PC), None, None, Some(Loc::Computer), 0, Some(self.tree.computer_open)),
                            R::Node(pa, d, n, drive) => (
                                n.clone(),
                                None,
                                Some(if *drive { format!("p:{}", pa.display()) } else { "d".into() }),
                                Some(pa.clone()),
                                Some(Loc::Path(pa.clone())),
                                *d,
                                Some(self.tree.open.contains(pa)),
                            ),
                        };
                        crate::testkit::hot(format!("side:{label}"), rect, true);
                        let active = loc.as_ref() == Some(&cur);
                        let is_target = drag.is_some()
                            && path.as_ref().is_some_and(|pa| crate::dnd::hover(ctx).is_some_and(|h| rect.contains(h)) && drag.as_ref().is_some_and(|(_, v)| drop_ok(ctx, v, pa)));
                        if is_target {
                            *drop_target = path.clone();
                        }
                        if is_target {
                            p.rect_filled(rect, 6.0, SELECT());
                            p.rect_stroke(rect, 6.0, Stroke::new(1.5, ACCENT()), StrokeKind::Inside);
                        } else if active {
                            p.rect_filled(rect, 6.0, SELECT_INACTIVE());
                            p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 7.0), vec2(3.0, 16.0)), 2.0, ACCENT());
                        } else {
                            let h = anim(ui, resp.id.with("h"), resp.hovered());
                            p.rect_filled(rect, 8.0, HOVER().gamma_multiply(h));
                        }
                        let x0 = rect.left() + 8.0 + depth as f32 * 14.0;
                        if let Some(open) = exp {
                            p.text(Pos2::new(x0 + 7.0, rect.center().y), Align2::CENTER_CENTER, if open { ic::CHEV_D } else { ic::CHEV_R }, icon_font(10.0), TXT_DIM());
                            let cr = Rect::from_center_size(Pos2::new(x0 + 7.0, rect.center().y), vec2(20.0, 28.0));
                            crate::testkit::hot(format!("chev:{label}"), cr, true);
                            let cresp = ui.interact(cr, ui.scope_id().with(("chev", i)), Sense::click());
                            if cresp.clicked() {
                                match &rows[i] {
                                    R::Computer => toggle_computer = true,
                                    R::Node(pa, ..) => toggles.push(pa.clone()),
                                    _ => {}
                                }
                            }
                        }
                        let ix = x0 + 20.0;
                        let ic_rect = Rect::from_center_size(Pos2::new(ix + 9.0, rect.center().y), vec2(18.0, 18.0));
                        if let Some(g) = glyph {
                            let col = if g == ic::STAR_FILL { Color32::from_rgb(255, 205, 90) } else { ACCENT() };
                            p.text(ic_rect.center(), Align2::CENTER_CENTER, g, icon_font(15.0), col);
                        } else if let Some(k) = &key
                            && let Some(t) = icons.get(ctx, k)
                        {
                            p.image(t.id(), ic_rect, UV, Color32::WHITE);
                        }
                        p.with_clip_rect(rect).text(Pos2::new(ix + 26.0, rect.center().y), Align2::LEFT_CENTER, &label, FontId::proportional(15.0), TXT());
                        if resp.clicked()
                            && let Some(l) = &loc
                        {
                            acts.push(Action::Nav(f, l.clone()));
                        }
                        if resp.middle_clicked()
                            && let Some(l) = &loc
                        {
                            acts.push(Action::NewTab(f, l.clone()));
                        }
                        if let Some(pa) = &path {
                            resp.context_menu(|ui| {
                                if mi(ui, ic::OPEN_NEW, "Yeni sekmede aç", "", true) {
                                    acts.push(Action::NewTab(f, Loc::Path(pa.clone())));
                                }
                                let is_fav = favs.contains(pa);
                                if mi(ui, if is_fav { ic::STAR } else { ic::STAR_FILL }, if is_fav { "Favorilerden kaldır" } else { "Favorilere ekle" }, "", true) {
                                    acts.push(Action::ToggleFav(pa.clone()));
                                }
                                if mi(ui, ic::PASTE, "Buraya yapıştır", "", self.clipboard.is_some() || self.sys_clip) {
                                    acts.push(Action::PasteInto(pa.clone()));
                                }
                            });
                        }
                    }
                });
            });
        if toggle_computer {
            self.tree.computer_open = !self.tree.computer_open;
        }
        for p in toggles {
            self.toggle_tree(ctx, &p);
        }
        self.actions.extend(acts);
    }

    /// Önizleme ve ayrıntı paneli: büyük simge/küçük resim, ad, tür ve özellik satırları.
    pub fn preview_panel(&mut self, root: &mut Ui, ctx: &egui::Context) {
        let t = self.tab(self.focus.min(self.panes.len() - 1));
        let total: u64 = t.entries.iter().filter(|e| t.sel.contains(&e.name)).map(|e| e.size).sum();
        let one = t.cursor.and_then(|c| t.entries.get(c)).filter(|e| t.sel.len() == 1 && t.sel.contains(&e.name)).cloned();
        let dir_path = t.path().map(|p| p.to_path_buf());
        let nsel = t.sel.len();
        egui::Panel::right("preview")
            .default_size(320.0)
            .size_range(240.0..=900.0)
            .resizable(true)
            .frame(egui::Frame::NONE.fill(PANEL()).inner_margin(Margin::same(16)))
            .show(root, |ui| {
                ui.label(egui::RichText::new("AYRINTILAR").size(11.5).color(TXT_DIM()).strong());
                ui.add_space(8.0);
                match one {
                    None if nsel > 1 => {
                        ui.label(egui::RichText::new(format!("{nsel} öğe seçili")).size(18.0).strong());
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(format!("Toplam dosya boyutu: {}", fsx::fmt_size(total))).color(TXT_DIM()));
                    }
                    None => {
                        ui.add_space(24.0);
                        ui.vertical_centered(|ui| {
                            ui.label(egui::RichText::new(ic::DOC).font(icon_font(36.0)).color(BORDER()));
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("Ayrıntıları görmek için\nbir öğe seçin").color(TXT_DIM()));
                        });
                    }
                    Some(e) => {
                        // Üst kısım: büyük simge + ad + tür
                        ui.horizontal(|ui| {
                            let (tile, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                            ui.painter().rect_filled(tile, 12.0, BG());
                            let key = icons::key_for(&e.name, e.dir);
                            if let Some(tx) = self.icons.get(ctx, &key) {
                                ui.painter().image(tx.id(), Rect::from_center_size(tile.center(), vec2(36.0, 36.0)), UV, Color32::WHITE);
                            }
                            ui.vertical(|ui| {
                                ui.add(egui::Label::new(egui::RichText::new(&e.name).size(16.0).strong()).wrap());
                                ui.label(egui::RichText::new(fsx::kind_of(&e)).color(TXT_DIM()).size(13.0));
                            });
                        });
                        ui.add_space(12.0);
                        let row = |ui: &mut Ui, k: &str, v: String| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(k).color(TXT_DIM()).size(13.0));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.add(egui::Label::new(egui::RichText::new(v).size(13.0)).truncate());
                                });
                            });
                        };
                        egui::Frame::NONE.fill(BG()).corner_radius(10.0).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            if !e.dir {
                                row(ui, "Boyut", fsx::fmt_size(e.size));
                            }
                            row(ui, "Değiştirilme", sys::fmt_time(e.mtime));
                            if self.prev.tex.is_some() && !e.dir {
                                row(ui, "Boyutlar", format!("{} × {} px", self.prev.dims.0, self.prev.dims.1));
                            }
                            if let Some(d) = &dir_path {
                                row(ui, "Konum", d.display().to_string());
                            }
                        });
                        ui.add_space(12.0);
                        if self.prev.loading {
                            ui.label(egui::RichText::new("Yükleniyor…").color(TXT_DIM()));
                        } else if let Some(tex) = &self.prev.tex {
                            let w = ui.available_width();
                            let s = tex.resolution_vec2();
                            let sz = if s.x > w { s * (w / s.x) } else { s };
                            ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), sz)).corner_radius(10.0));
                        } else if let Some(txt) = &self.prev.text {
                            egui::Frame::NONE.fill(BG()).corner_radius(10.0).inner_margin(Margin::same(10)).show(ui, |ui| {
                                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                                    ui.add(egui::Label::new(egui::RichText::new(txt).monospace().size(12.5)).extend());
                                });
                            });
                        } else if !e.dir {
                            ui.label(egui::RichText::new("Bu dosya türü için önizleme yok").color(TXT_DIM()));
                        }
                    }
                }
            });
    }

    pub fn drag_overlay(&mut self, ctx: &egui::Context) {
        let Some((from, v)) = &self.drag else { return };
        if *from == crate::app::EXT {
            return; // imleci ve ipucunu işletim sistemi çizer
        }
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let (c, s) = crate::dnd::mods(ctx);
        let verb = match &self.drop_target {
            Some(t) if crate::app::drag_kind(v, t, c, s) == Kind::Copy => "+ kopyala",
            Some(_) => "taşı",
            None if c => "+ kopyala",
            None => "taşı",
        };
        let txt = format!("{} öğe · {verb}", v.len());
        egui::Area::new(hid("dragghost")).order(egui::Order::Tooltip).fixed_pos(pos + vec2(16.0, 16.0)).interactable(false).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| ui.label(txt));
        });
    }

    pub fn pane_ui(&mut self, ui: &mut Ui, ctx: &egui::Context, pi: usize) {
        let pane_rect = ui.max_rect();
        if ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| pane_rect.contains(p))) {
            self.focus = pi;
        }
        let focused = self.focus == pi;
        let App { panes, icons, actions, drag, drop_target, clipboard, sys_clip, favs, drives, quick, recents, dual, probe_scroll, focus_search, job, thumbs, settings, .. } = self;
        let _ = job;
        let pane = &mut panes[pi];
        let active = pane.active;
        let mut sh = Shared { icons, actions, drag, drop_target, clipboard: clipboard.as_ref(), can_paste: clipboard.is_some() || *sys_clip, thumbs, icon_scale: settings.icon_scale, thumbs_on: settings.thumbnails, hide_recents: settings.hide_recents, favs, dual: *dual, pi, focused };

        // ── Sekmeler ──
        egui::Panel::top(("tabs", pi)).frame(egui::Frame::NONE.fill(PANEL()).inner_margin(Margin { left: 8, right: 8, top: 8, bottom: 0 })).show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                let n = pane.tabs.len();
                for k in 0..n {
                    let title = pane.tabs[k].title();
                    let g = ui.painter().layout_no_wrap(title.clone(), FontId::proportional(13.0), TXT());
                    let w = (g.size().x + 60.0).clamp(104.0, 200.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
                    let is_act = k == active;
                    crate::testkit::hot(format!("tab:{title}"), rect, true);
                    let hv = anim(ui, resp.id.with("h"), resp.hovered() && !is_act);
                    let p = ui.painter();
                    // Etkin sekme içerik rengine akar (alttaki alanla birleşir); pasif sekme hover'da belirir.
                    let top = CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 };
                    p.rect_filled(rect.expand2(vec2(0.0, 0.0)), top, HOVER().gamma_multiply(hv * 0.8));
                    if is_act {
                        p.rect_filled(rect.expand2(vec2(0.0, 1.0)), top, if focused { SURFACE() } else { BG() });
                    }
                    let glyph = match pane.tabs[k].loc {
                        Loc::Home => ic::HOME,
                        Loc::Computer => ic::PC,
                        Loc::Path(_) => ic::FOLDER,
                    };
                    p.text(Pos2::new(rect.left() + 20.0, rect.center().y), Align2::CENTER_CENTER, glyph, icon_font(12.5), if is_act { TXT() } else { TXT_DIM() });
                    p.with_clip_rect(Rect::from_min_max(rect.min + vec2(34.0, 0.0), Pos2::new(rect.right() - 30.0, rect.bottom())))
                        .text(Pos2::new(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, &title, FontId::proportional(13.0), if is_act { TXT() } else { TXT_DIM() });
                    if n > 1 {
                        let cr = Rect::from_center_size(Pos2::new(rect.right() - 16.0, rect.center().y), vec2(22.0, 22.0));
                        crate::testkit::hot(format!("tabx:{title}"), cr, true);
                        let cresp = ui.interact(cr, ui.scope_id().with(("tabx", pi, k)), Sense::click());
                        if cresp.hovered() {
                            ui.painter().rect_filled(cr, 5.0, HOVER());
                        }
                        if is_act || resp.hovered() || cresp.hovered() {
                            ui.painter().text(cr.center(), Align2::CENTER_CENTER, ic::CLOSE, icon_font(10.0), TXT_DIM());
                        }
                        if cresp.clicked() {
                            sh.actions.push(Action::CloseTab(pi, k));
                        }
                    }
                    if resp.clicked() {
                        sh.actions.push(Action::Switch(pi, k));
                    }
                    // Sürüklerken sekmenin üzerinde durmak: bırakınca o sekmenin klasörüne gider; yarım saniye beklenirse sekme açılır.
                    let tid = hid(("tabhover", pi, k));
                    if let Some(h) = crate::dnd::hover(ctx).filter(|h| sh.drag.is_some() && rect.contains(*h)) {
                        let _ = h;
                        if let Loc::Path(tp) = &pane.tabs[k].loc
                            && sh.drop_target.is_none()
                            && sh.drag.as_ref().is_some_and(|(_, v)| drop_ok(ctx, v, tp))
                        {
                            *sh.drop_target = Some(tp.clone());
                            ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.5, ACCENT()), StrokeKind::Inside);
                        }
                        let t0 = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(tid, Instant::now));
                        if k != active && t0.elapsed() >= std::time::Duration::from_millis(500) {
                            sh.actions.push(Action::Switch(pi, k));
                            ctx.data_mut(|d| d.remove::<Instant>(tid));
                        } else {
                            ctx.request_repaint_after(std::time::Duration::from_millis(100));
                        }
                    } else {
                        ctx.data_mut(|d| d.remove::<Instant>(tid));
                    }
                    if resp.middle_clicked() && n > 1 {
                        sh.actions.push(Action::CloseTab(pi, k));
                    }
                }
                if icon_btn(ui, ic::ADD, "Yeni sekme (Ctrl+T)", true, false) {
                    sh.actions.push(Action::NewTab(pi, pane.tabs[active].loc.clone()));
                }
            });
        });

        let tab = &mut pane.tabs[active];

        // ── Gezinme ──
        egui::Panel::top(("nav", pi)).frame(egui::Frame::NONE.fill(BG()).inner_margin(Margin::symmetric(10, 4))).show(ui, |ui| {
            // Birleşik gezinme + adres + arama çubuğu: tek yuvarlak yüzey.
            let bar = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 32.0));
            ui.allocate_rect(bar, Sense::hover());
            ui.painter().rect_filled(bar, 8.0, SURFACE());
            ui.scope_builder(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(2.0, 2.0))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if icon_btn(ui, ic::BACK, "Geri (Alt+←)", !tab.back.is_empty(), false) {
                    sh.actions.push(Action::Back(pi));
                }
                if icon_btn(ui, ic::FWD, "İleri (Alt+→)", !tab.fwd.is_empty(), false) {
                    sh.actions.push(Action::Fwd(pi));
                }
                if icon_btn(ui, ic::UP, "Üst klasör (Alt+↑)", tab.loc != Loc::Home, false) {
                    sh.actions.push(Action::Up(pi));
                }
                if icon_btn(ui, ic::REFRESH, "Yenile (F5)", true, false) {
                    sh.actions.push(Action::Refresh(pi));
                }
                sep(ui);
                let avail = ui.available_width();
                // Çok dar panelde arama kutusu gizlenir; adres çubuğu yer kazanır.
                let show_search = avail >= 330.0;
                let search_w = if show_search { (avail * 0.32).clamp(120.0, 260.0) } else { 0.0 };
                let w = (avail - search_w - if show_search { 10.0 } else { 0.0 }).max(80.0);
                breadcrumb(ui, ctx, tab, &mut sh, w);
                if show_search {
                    sep(ui);
                    ui.label(egui::RichText::new(ic::SEARCH).font(icon_font(14.0)).color(TXT_DIM()));
                    let id = hid(("search", pi));
                    if *focus_search && focused {
                        ctx.memory_mut(|m| m.request_focus(id));
                        *focus_search = false;
                    }
                    let sr = ui.add_enabled(
                        tab.path().is_some(),
                        egui::TextEdit::singleline(&mut tab.filter).id(id).desired_width(search_w - 36.0).frame(egui::Frame::NONE).margin(Margin::symmetric(4, 6)).align(Align2::LEFT_CENTER).min_size(vec2(search_w - 36.0, 30.0)).hint_text(if search_w > 210.0 { "Ara · Enter: alt klasörler" } else { "Ara" }),
                    );
                    crate::testkit::hot("search", sr.rect, tab.path().is_some());
                    if sr.changed() {
                        if tab.mode == Mode::Search {
                            sh.actions.push(Action::ReBrowse(pi));
                        } else {
                            tab.recompute_view();
                        }
                    }
                    if sr.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        sh.actions.push(Action::DeepSearch(pi));
                    }

                }
            });
        });

        // ── Durum çubuğu ──
        egui::Panel::bottom(("status", pi)).frame(egui::Frame::NONE.fill(BG()).inner_margin(Margin::symmetric(16, 6))).show(ui, |ui| {
            ui.horizontal(|ui| {
                let n = tab.count();
                let mut s = fmt_total(n);
                if tab.view.is_some() {
                    s += &format!(" (toplam {})", tab.entries.len());
                }
                if tab.mode == Mode::Search {
                    s += " · arama sonuçları";
                }
                ui.label(egui::RichText::new(s).size(13.0).color(TXT_DIM()));
                if tab.loading {
                    ui.label(egui::RichText::new("· yükleniyor…").size(13.0).color(ACCENT()));
                } else if let Some(ms) = tab.final_ms {
                    ui.label(egui::RichText::new(format!("· {ms:.0} ms")).size(13.0).color(TXT_DIM()));
                }
                if !tab.sel.is_empty() {
                    let sz: u64 = if tab.sel.len() <= 50_000 { tab.entries.iter().filter(|e| tab.sel.contains(&e.name)).map(|e| e.size).sum() } else { 0 };
                    ui.label(egui::RichText::new(format!("· {} seçili · {}", tab.sel.len(), fsx::fmt_size(sz))).size(13.0).color(TXT()));
                }
                if let Some(e) = &tab.err {
                    ui.label(egui::RichText::new(e).size(13.0).color(WARN()));
                }
            });
        });

        // ── İçerik ──
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BG())).show(ui, |ui| match tab.loc.clone() {
            Loc::Home => home_page(ui, ctx, &mut sh, quick, drives, recents),
            Loc::Computer => computer_page(ui, ctx, &mut sh, drives),
            Loc::Path(root) => {
                if let Some(e) = &tab.err {
                    ui.add_space(20.0);
                    ui.label(egui::RichText::new(format!("Klasör açılamadı: {e}")).color(WARN()));
                    return;
                }
                let list_rect = ui.available_rect_before_wrap();
                let bg = ui.interact(list_rect, hid(("listbg", pi)), Sense::click_and_drag());
                if bg.secondary_clicked() {
                    tab.sel.clear();
                }
                bg.context_menu(|ui| blank_menu(ui, tab, &mut sh, &root));
                if bg.clicked() {
                    tab.sel.clear();
                    tab.rename = None;
                }
                let probe = if focused { *probe_scroll } else { None };
                match tab.view_mode {
                    ViewMode::Details => draw_details(ui, ctx, tab, &mut sh, &root, probe),
                    ViewMode::List => draw_grid(ui, ctx, tab, &mut sh, &root, false),
                    ViewMode::Icons => draw_grid(ui, ctx, tab, &mut sh, &root, true),
                }
                rubber_band(ui, ctx, tab, &bg);
                if sh.drag.as_ref().is_some_and(|(_, v)| drop_ok(ctx, v, &root))
                    && sh.drop_target.is_none()
                    && crate::dnd::hover(ctx).is_some_and(|h| list_rect.contains(h))
                {
                    *sh.drop_target = Some(root.clone());
                    ui.painter().rect_stroke(list_rect.shrink(2.0), 6.0, Stroke::new(1.5, ACCENT()), StrokeKind::Inside);
                }
            }
        });
    }
}

// ───────────── Adres çubuğu (breadcrumb) ─────────────

fn crumbs(loc: &Loc) -> Vec<(String, Loc)> {
    match loc {
        Loc::Home => vec![("Ana Sayfa".into(), Loc::Home)],
        Loc::Computer => vec![("Bu Bilgisayar".into(), Loc::Computer)],
        Loc::Path(p) => {
            let mut out = vec![("Bu Bilgisayar".to_string(), Loc::Computer)];
            let mut acc = PathBuf::new();
            for c in p.components() {
                acc.push(c);
                match c {
                    std::path::Component::Prefix(x) => out.push((x.as_os_str().to_string_lossy().into_owned(), Loc::Path(acc.join("\\")))),
                    std::path::Component::Normal(n) => out.push((n.to_string_lossy().into_owned(), Loc::Path(acc.clone()))),
                    _ => {}
                }
            }
            out
        }
    }
}

fn breadcrumb(ui: &mut Ui, ctx: &egui::Context, tab: &mut Tab, sh: &mut Shared, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
    let pi = sh.pi;
    if tab.editing {
        let id = hid(("addr", pi));
        let mut te = egui::TextEdit::singleline(&mut tab.addr).id(id).frame(egui::Frame::NONE).margin(Margin::symmetric(8, 6)).desired_width(width);
        if tab.addr_err {
            te = te.text_color(WARN());
        }
        let r = ui.put(rect, te);
        crate::testkit::hot("addredit", rect, true);
        if tab.addr_focus {
            r.request_focus();
            if let Some(mut st) = egui::TextEdit::load_state(ctx, id) {
                let n = tab.addr.chars().count();
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
                st.store(ctx, id);
            }
            tab.addr_focus = false;
        }
        if r.changed() {
            tab.addr_err = false;
        }
        if r.lost_focus() {
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                let s = tab.addr.trim().trim_matches('"').to_string();
                let p = PathBuf::from(&s);
                if s.is_empty() {
                    sh.actions.push(Action::Nav(pi, Loc::Home));
                } else if p.is_dir() {
                    sh.actions.push(Action::Nav(pi, Loc::Path(p)));
                } else {
                    tab.addr_err = true;
                    tab.addr_focus = true;
                    return;
                }
            }
            tab.editing = false;
        }
        return;
    }
    crate::testkit::hot("addrend", Rect::from_min_size(Pos2::new(rect.right() - 20.0, rect.top()), vec2(16.0, rect.height())), true);
    let bgr = ui.interact(rect, hid(("crumbbg", pi)), Sense::click());
    let p = ui.painter();
    let bh = anim(ui, bgr.id.with("h"), bgr.hovered());
    p.rect_filled(rect, 8.0, HOVER().gamma_multiply(bh * 0.6));
    if bgr.clicked() {
        tab.editing = true;
        tab.addr_focus = true;
        tab.addr = tab.path().map(|p| p.display().to_string()).unwrap_or_default();
    }
    let segs = crumbs(&tab.loc);
    let font = FontId::proportional(15.0);
    let widths: Vec<f32> = segs.iter().map(|(l, _)| ui.painter().layout_no_wrap(l.clone(), font.clone(), TXT()).size().x + 16.0).collect();
    let chev = 18.0;
    let avail = rect.width() - 16.0;
    // Sığmayan baştaki bölümleri at; sondakiler kalsın.
    let mut start = segs.len() - 1;
    let mut used = widths[start];
    while start > 0 && used + widths[start - 1] + chev < avail - 56.0 {
        start -= 1;
        used += widths[start] + chev;
    }
    let mut x = rect.left() + 8.0;
    if start > 0 {
        ui.painter().text(Pos2::new(x + 8.0, rect.center().y), Align2::CENTER_CENTER, "…", font.clone(), TXT_DIM());
        x += 26.0;
    }
    for (k, (label, loc)) in segs.iter().enumerate().skip(start) {
        if k > start || start > 0 {
            ui.painter().text(Pos2::new(x + chev / 2.0, rect.center().y), Align2::CENTER_CENTER, ic::CHEV_R, icon_font(9.0), TXT_DIM());
            x += chev;
        }
        let r = Rect::from_min_size(Pos2::new(x, rect.top() + 4.0), vec2(widths[k], rect.height() - 8.0));
        crate::testkit::hot(format!("crumb:{label}"), r, true);
        let resp = ui.interact(r, hid(("crumb", pi, k)), Sense::click());
        let last = k == segs.len() - 1;
        let is_drop = matches!(loc, Loc::Path(_)) && sh.drag.as_ref().is_some_and(|(_, v)| matches!(loc, Loc::Path(dp) if drop_ok(ctx, v, dp))) && crate::dnd::hover(ctx).is_some_and(|h| r.contains(h));
        if is_drop && let Loc::Path(dp) = loc {
            *sh.drop_target = Some(dp.clone());
        }
        if resp.hovered() || is_drop {
            ui.painter().rect_filled(r, 5.0, HOVER());
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, label, font.clone(), if last { TXT() } else { TXT_DIM() });
        if resp.clicked() {
            sh.actions.push(Action::Nav(pi, loc.clone()));
        }
        x += widths[k];
    }
}

// ───────────── Ana sayfa / Bu bilgisayar ─────────────

#[allow(clippy::too_many_arguments)]
fn card(ui: &mut Ui, ctx: &egui::Context, sh: &mut Shared, size: egui::Vec2, icon_key: Option<&str>, glyph: Option<(&str, Color32)>, title: &str, sub: &str, bar: Option<(f32, String)>) -> Response {
    // Kompakt, düz satır: dinlenirken çerçevesiz; hover'da hafif duman tonu.
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    crate::testkit::hot(format!("card:{title}"), rect, true);
    let h = anim(ui, resp.id.with("h"), resp.hovered());
    let p = ui.painter();
    p.rect_filled(rect, 8.0, mix(SURFACE().gamma_multiply(0.6), HOVER(), h));
    let ic_c = Pos2::new(rect.left() + 20.0, rect.top() + 22.0);
    if let Some((g, c)) = glyph {
        p.text(ic_c, Align2::CENTER_CENTER, g, icon_font(16.0), c);
    } else if let Some(k) = icon_key
        && let Some(t) = sh.icons.get(ctx, k)
    {
        p.image(t.id(), Rect::from_center_size(ic_c, vec2(22.0, 22.0)), UV, Color32::WHITE);
    }
    let tx = rect.left() + 40.0;
    let clip = rect.shrink2(vec2(6.0, 2.0));
    if let Some((used, text)) = bar {
        p.with_clip_rect(clip).text(Pos2::new(tx, rect.top() + 7.0), Align2::LEFT_TOP, title, FontId::proportional(13.5), TXT());
        p.with_clip_rect(clip).text(Pos2::new(rect.right() - 12.0, rect.top() + 9.0), Align2::RIGHT_TOP, format!("%{:.0}", used * 100.0), FontId::proportional(11.5), TXT_DIM());
        // Kapasite göstergesi: 3 px ince çubuk; yalnızca dolu diskte renk değişir.
        let b = Rect::from_min_size(Pos2::new(tx, rect.top() + 28.0), vec2(rect.right() - 12.0 - tx, 3.0));
        p.rect_filled(b, 1.5, BG());
        let col = if used > 0.9 { Color32::from_rgb(214, 96, 96) } else if used > 0.75 { Color32::from_rgb(214, 168, 84) } else { ACCENT() };
        p.rect_filled(Rect::from_min_size(b.min, vec2((b.width() * used.clamp(0.0, 1.0)).max(3.0), 3.0)), 1.5, col);
        p.with_clip_rect(clip).text(Pos2::new(tx, rect.top() + 36.0), Align2::LEFT_TOP, format!("{sub} · {text}"), FontId::proportional(11.0), TXT_DIM());
    } else {
        p.with_clip_rect(clip).text(Pos2::new(tx, rect.center().y), Align2::LEFT_CENTER, title, FontId::proportional(13.5), TXT());
    }
    resp
}

fn section(ui: &mut Ui, text: &str) {
    ui.add_space(14.0);
    ui.label(egui::RichText::new(text).size(13.0).color(TXT_DIM()).strong());
    ui.add_space(6.0);
}

fn drive_cards(ui: &mut Ui, ctx: &egui::Context, sh: &mut Shared, drives: &[sys::Drive]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for d in drives {
            let used = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
            let bar = (d.total > 0).then(|| (used, format!("{} boş / {}", fsx::fmt_size(d.free), fsx::fmt_size(d.total))));
            let key = format!("p:{}", d.root.display());
            let sub = if d.label.is_empty() { d.kind.to_string() } else { format!("{} · {}", d.label, d.kind) };
            let r = card(ui, ctx, sh, vec2(260.0, 58.0), Some(&key), None, &d.root.display().to_string(), &sub, bar);
            if r.clicked() {
                sh.actions.push(Action::Nav(sh.pi, Loc::Path(d.root.clone())));
            }
        }
    });
}

fn home_page(ui: &mut Ui, ctx: &egui::Context, sh: &mut Shared, quick: &[(String, PathBuf)], drives: &[sys::Drive], recents: &[Recent]) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.heading("Ana Sayfa");
                section(ui, "Hızlı erişim");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for (n, p) in quick {
                        let r = card(ui, ctx, sh, vec2(180.0, 36.0), Some("d"), None, n, "Klasör", None);
                        if r.clicked() {
                            sh.actions.push(Action::Nav(sh.pi, Loc::Path(p.clone())));
                        }
                    }
                });
                if !sh.favs.is_empty() {
                    section(ui, "Favoriler");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                        for p in sh.favs.to_vec() {
                            let n = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
                            let r = card(ui, ctx, sh, vec2(180.0, 36.0), None, Some((ic::STAR_FILL, Color32::from_rgb(255, 205, 90))), &n, &p.display().to_string(), None);
                            if r.clicked() {
                                sh.actions.push(Action::Nav(sh.pi, Loc::Path(p.clone())));
                            }
                            r.context_menu(|ui| {
                                if mi(ui, ic::STAR, "Favorilerden kaldır", "", true) {
                                    sh.actions.push(Action::ToggleFav(p.clone()));
                                }
                            });
                        }
                    });
                }
                section(ui, "Diskler");
                drive_cards(ui, ctx, sh, drives);
                if !sh.hide_recents {
                section(ui, "Son kullanılanlar");
                if recents.is_empty() {
                    ui.label(egui::RichText::new("Henüz son kullanılan öğe yok").color(TXT_DIM()));
                }
                for r in recents {
                    let (rect, resp) = ui.allocate_exact_size(vec2((ui.available_width() - 20.0).clamp(300.0, 900.0), 34.0), Sense::click());
                    crate::testkit::hot(format!("recent:{}", r.name), rect, true);
                    let p = ui.painter();
                    let h = anim(ui, resp.id.with("h"), resp.hovered());
                    p.rect_filled(rect, 8.0, HOVER().gamma_multiply(h));
                    let key = icons::key_for(&r.name, false);
                    if let Some(t) = sh.icons.get(ctx, &key) {
                        p.image(t.id(), Rect::from_center_size(Pos2::new(rect.left() + 18.0, rect.center().y), vec2(20.0, 20.0)), UV, Color32::WHITE);
                    }
                    p.with_clip_rect(rect).text(Pos2::new(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, &r.name, FontId::proportional(15.0), TXT());
                    p.text(Pos2::new(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, sys::fmt_time(r.mtime), FontId::proportional(13.0), TXT_DIM());
                    if resp.clicked() {
                        sh.actions.push(Action::Open(r.path.clone()));
                    }
                }
                }
                ui.add_space(24.0);
            });
        });
    });
}

fn computer_page(ui: &mut Ui, ctx: &egui::Context, sh: &mut Shared, drives: &[sys::Drive]) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(20.0);
        ui.vertical(|ui| {
            ui.heading("Bu Bilgisayar");
            section(ui, "Cihazlar ve sürücüler");
            drive_cards(ui, ctx, sh, drives);
        });
    });
}

// ───────────── Bağlam menüleri ─────────────

fn blank_menu(ui: &mut Ui, tab: &mut Tab, sh: &mut Shared, root: &Path) {
    let pi = sh.pi;
    let yeni = ui.menu_button("Yeni", |ui| {
        if mi(ui, ic::NEW_FOLDER, "Yeni klasör", "Ctrl+Shift+N", true) {
            sh.actions.push(Action::NewFolder);
        }
        if mi(ui, ic::DOC, "Yeni metin belgesi", "", true) {
            sh.actions.push(Action::NewFile);
        }
    });
    crate::testkit::hot("menu:Yeni", yeni.response.rect, true);
    if mi(ui, ic::PASTE, "Yapıştır", "Ctrl+V", sh.can_paste) {
        sh.actions.push(Action::PasteInto(root.to_path_buf()));
    }
    ui.separator();
    if mi(ui, ic::REFRESH, "Yenile", "F5", true) {
        sh.actions.push(Action::Refresh(pi));
    }
    ui.menu_button("Görünüm", |ui| {
        for (m, l) in [(ViewMode::Details, "Ayrıntılar"), (ViewMode::List, "Liste"), (ViewMode::Icons, "Büyük simgeler")] {
            if ui.selectable_label(tab.view_mode == m, l).clicked() {
                sh.actions.push(Action::SetView(m));
                ui.close();
            }
        }
    });
    ui.menu_button("Sırala", |ui| {
        for (c, l) in [(SortCol::Name, "Ad"), (SortCol::Date, "Değiştirilme tarihi"), (SortCol::Kind, "Tür"), (SortCol::Size, "Boyut")] {
            if ui.selectable_label(tab.sort.0 == c, l).clicked() {
                sh.actions.push(Action::Sort(pi, c));
                ui.close();
            }
        }
    });
    if mi(ui, ic::OPEN_NEW, "Yeni sekmede aç", "Ctrl+T", true) {
        sh.actions.push(Action::NewTab(pi, Loc::Path(root.to_path_buf())));
    }
    let is_fav = sh.favs.iter().any(|f| f == root);
    if mi(ui, ic::STAR_FILL, if is_fav { "Favorilerden kaldır" } else { "Bu klasörü favorilere ekle" }, "", true) {
        sh.actions.push(Action::ToggleFav(root.to_path_buf()));
    }
    if mi(ui, ic::FOLDER, "Tümünü seç", "Ctrl+A", true) {
        sh.actions.push(Action::SelectAll);
    }
}

fn item_menu(ui: &mut Ui, tab: &Tab, sh: &mut Shared, root: &Path, name: &str, dir: bool) {
    let pi = sh.pi;
    let full = root.join(name);
    let single = tab.sel.len() <= 1;
    if mi(ui, ic::FOLDER, "Aç", "Enter", single) {
        sh.actions.push(if dir { Action::Nav(pi, Loc::Path(full.clone())) } else { Action::Open(full.clone()) });
    }
    if dir && mi(ui, ic::OPEN_NEW, "Yeni sekmede aç", "", single) {
        sh.actions.push(Action::NewTab(pi, Loc::Path(full.clone())));
    }
    ui.separator();
    if mi(ui, ic::CUT, "Kes", "Ctrl+X", true) {
        sh.actions.push(Action::Cut);
    }
    if mi(ui, ic::COPY, "Kopyala", "Ctrl+C", true) {
        sh.actions.push(Action::Copy);
    }
    if dir && mi(ui, ic::PASTE, "Buraya yapıştır", "", sh.can_paste && single) {
        sh.actions.push(Action::PasteInto(full.clone()));
    }
    if sh.dual {
        if mi(ui, ic::COPY, "Karşı panele kopyala", "", true) {
            sh.actions.push(Action::CopyToOther(Kind::Copy));
        }
        if mi(ui, ic::FWD, "Karşı panele taşı", "", true) {
            sh.actions.push(Action::CopyToOther(Kind::Move));
        }
    }
    ui.separator();
    if mi(ui, ic::RENAME, "Yeniden adlandır", "F2", tab.sel.len() == 1) {
        sh.actions.push(Action::StartRename);
    }
    if mi(ui, ic::DELETE, "Sil (Geri Dönüşüm Kutusu)", "Del", true) {
        sh.actions.push(Action::Delete);
    }
    if mi(ui, ic::INFO, "Özellikler", "", single) {
        sh.actions.push(Action::Properties);
    }
    if mi(ui, ic::DOC, "Yolu kopyala", "", true) {
        sh.actions.push(Action::CopyPath);
    }
    if dir {
        let is_fav = sh.favs.contains(&full);
        if mi(ui, ic::STAR_FILL, if is_fav { "Favorilerden kaldır" } else { "Favorilere ekle" }, "", single) {
            sh.actions.push(Action::ToggleFav(full));
        }
    }
    ui.separator();
    if mi(ui, ic::NEW_FOLDER, "Yeni klasör", "Ctrl+Shift+N", true) {
        sh.actions.push(Action::NewFolder);
    }
}

// ───────────── Liste görünümleri ─────────────

/// Satır/hücre etkileşimi: seçim, sürükleme, çift tık, bağlam menüsü.
fn interact_item(ui: &mut Ui, ctx: &egui::Context, resp: &Response, tab: &mut Tab, idx: usize, sh: &mut Shared, root: &Path) {
    let (dir, in_sel) = (tab.entries[idx].dir, tab.sel.contains(&tab.entries[idx].name));
    if resp.clicked() {
        let m = ctx.input(|i| i.modifiers);
        tab.click_select(idx, m.command, m.shift);
        tab.rename = None;
    }
    if resp.secondary_clicked() && !in_sel {
        tab.select_only(idx);
    }
    if resp.drag_started() {
        if !in_sel {
            tab.select_only(idx);
        }
        *sh.drag = Some((sh.pi, tab.sel_paths()));
        crate::dnd::trace(format!("drag start n={}", tab.sel.len()));
    }
    if resp.double_clicked() {
        let full = root.join(&tab.entries[idx].name);
        sh.actions.push(if dir { Action::Nav(sh.pi, Loc::Path(full)) } else { Action::Open(full) });
    }
    if dir
        && let Some((_, v)) = sh.drag.as_ref()
    {
        let full = root.join(&tab.entries[idx].name);
        if crate::dnd::hover(ctx).is_some_and(|h| resp.rect.contains(h)) && drop_ok(ctx, v, &full) {
            *sh.drop_target = Some(full);
            ui.painter().rect_stroke(resp.rect, 6.0, Stroke::new(1.5, ACCENT()), StrokeKind::Inside);
        }
    }
    let name = tab.entries[idx].name.clone();
    resp.context_menu(|ui| item_menu(ui, tab, sh, root, &name, dir));
}

/// Dikdörtgenin (içerik koordinatı: y kaydırma dahil, üstten) kestiği öğelerin görünüm konumları.
fn band_hits(tab: &Tab, r: Rect) -> Vec<usize> {
    let (inner, cw, ch) = tab.lay;
    let n = tab.count();
    if n == 0 || ch <= 0.0 {
        return vec![];
    }
    let cols = if cw > 0.0 { tab.cols.max(1) } else { 1 };
    let lo = (r.top() / ch).floor().max(0.0) as usize;
    let hi = ((r.bottom() / ch).floor().max(0.0) as usize).min((n - 1) / cols);
    let (rx0, rx1) = (r.left() - inner.left(), r.right() - inner.left());
    let mut out = vec![];
    for row in lo..=hi {
        for c in 0..cols {
            if cw > 0.0 {
                let x0 = 6.0 + c as f32 * cw;
                if x0 + cw - 4.0 < rx0 || x0 > rx1 {
                    continue;
                }
            }
            let pos = row * cols + c;
            if pos < n {
                out.push(pos);
            }
        }
    }
    out
}

/// Boş alanda sol tuşla sürükleyerek seçim dikdörtgeni; Ctrl ile mevcut seçimi tersler. Kenara yaklaşınca liste kayar.
fn rubber_band(ui: &mut Ui, ctx: &egui::Context, tab: &mut Tab, bg: &Response) {
    let inner = tab.lay.0;
    let (down, pos, origin, ctrl) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos(), i.pointer.press_origin(), i.modifiers.command));
    if bg.drag_started_by(egui::PointerButton::Primary)
        && let Some(o) = origin
        && inner.contains(o)
    {
        let base = if ctrl { tab.sel.clone() } else { std::collections::HashSet::new() };
        tab.sel = base.clone();
        tab.rename = None;
        tab.band = Some(crate::app::Band { start: Pos2::new(o.x, o.y - inner.top() + tab.scroll_y), base });
    }
    let Some(b) = tab.band.as_ref() else { return };
    let (Some(p), true) = (pos, down) else {
        tab.band = None;
        return;
    };
    let (start, base) = (b.start, b.base.clone());
    let dy = if p.y < inner.top() + 24.0 { -(inner.top() + 24.0 - p.y).min(48.0) / 3.0 } else if p.y > inner.bottom() - 24.0 { (p.y - inner.bottom() + 24.0).min(48.0) / 3.0 } else { 0.0 };
    if dy != 0.0 {
        tab.restore_scroll = Some((tab.scroll_y + dy).max(0.0));
        ctx.request_repaint();
    }
    let cur = Pos2::new(p.x.clamp(inner.left(), inner.right()), p.y.clamp(inner.top(), inner.bottom()) - inner.top() + tab.scroll_y);
    let hits = band_hits(tab, Rect::from_two_pos(start, cur));
    let mut sel = base;
    for &h in &hits {
        let name = &tab.entries[tab.entry_at(h)].name;
        if !(ctrl && sel.remove(name)) {
            sel.insert(name.clone());
        }
    }
    if let (Some(&f), Some(&l)) = (hits.first(), hits.last()) {
        tab.anchor = Some(tab.entry_at(f));
        tab.cursor = Some(tab.entry_at(l));
    }
    tab.sel = sel;
    let off = vec2(0.0, inner.top() - tab.scroll_y);
    let rc = Rect::from_two_pos(start, cur).translate(off);
    let pt = ui.painter().with_clip_rect(inner);
    pt.rect_filled(rc, 2.0, ACCENT().gamma_multiply(0.16));
    pt.rect_stroke(rc, 2.0, Stroke::new(1.0, ACCENT().gamma_multiply(0.8)), StrokeKind::Inside);
}

/// Sürüklenen öğeler `dst` klasörüne (şu anki Ctrl/Shift ile) bırakılabilir mi?
fn drop_ok(ctx: &egui::Context, v: &[PathBuf], dst: &Path) -> bool {
    let (c, s) = crate::dnd::mods(ctx);
    crate::app::can_drop(v, dst, crate::app::drag_kind(v, dst, c, s) == Kind::Copy)
}

fn is_cut(sh: &Shared, root: &Path, name: &str) -> bool {
    match sh.clipboard {
        Some((Kind::Move, v)) => v.iter().any(|p| p.parent() == Some(root) && p.file_name().is_some_and(|n| n.to_string_lossy() == name)),
        _ => false,
    }
}

fn rename_editor(ui: &mut Ui, ctx: &egui::Context, tab: &mut Tab, rect: Rect, sh: &mut Shared) {
    let Some(r) = tab.rename.as_mut() else { return };
    let id = hid(("rename", sh.pi));
    let te = egui::TextEdit::singleline(&mut r.buf).id(id).margin(Margin::symmetric(6, 3)).desired_width(rect.width());
    let resp = ui.put(rect, te);
    crate::testkit::hot("renameedit", rect, true);
    if !r.focused {
        resp.request_focus();
        let stem = match r.buf.rfind('.') {
            Some(i) if i > 0 => r.buf[..i].chars().count(),
            _ => r.buf.chars().count(),
        };
        if let Some(mut st) = egui::TextEdit::load_state(ctx, id) {
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(stem))));
            st.store(ctx, id);
        }
        r.focused = true;
        return;
    }
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        tab.rename = None;
    } else if resp.lost_focus() {
        let (o, n) = (r.orig.clone(), r.buf.trim().to_string());
        if n.is_empty() || !ops::valid_name(&n) {
            sh.actions.push(Action::RenameCommit(sh.pi, o.clone(), o));
        } else {
            sh.actions.push(Action::RenameCommit(sh.pi, o, n));
        }
    }
}

/// Satırın bıraktığı kaydırma ihtiyacını hesaplar (ok tuşlarıyla gezinirken).
fn scroll_target(tab: &mut Tab, row_h: f32, cols: usize) -> Option<f32> {
    if let Some(y) = tab.restore_scroll
        && !tab.loading
    {
        tab.restore_scroll = None;
        return Some(y);
    }
    let pos = tab.scroll_to.take()?;
    let row = pos / cols.max(1);
    let top = row as f32 * row_h;
    if top < tab.scroll_y {
        Some(top)
    } else if top + row_h > tab.scroll_y + tab.view_h {
        Some(top + row_h - tab.view_h)
    } else {
        None
    }
}

fn draw_details(ui: &mut Ui, ctx: &egui::Context, tab: &mut Tab, sh: &mut Shared, root: &Path, probe: Option<f32>) {
    let pi = sh.pi;
    // Başlık
    let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    let w = hr.width();
    let (show_kind, show_date) = (w >= 760.0, w >= 520.0);
    let c_size = hr.right() - 30.0;
    let c_kind = hr.right() - 320.0;
    let c_date = if show_kind { hr.right() - 470.0 } else { hr.right() - 330.0 };
    let c_name = hr.left() + 14.0;
    let name_end = if show_date { c_date - 6.0 } else { c_size - 90.0 };
    let mut cells = vec![(SortCol::Name, "Ad", Rect::from_min_max(hr.min, Pos2::new(name_end, hr.bottom())))];
    if show_date {
        cells.push((SortCol::Date, "Değiştirilme tarihi", Rect::from_min_max(Pos2::new(c_date - 6.0, hr.top()), Pos2::new(if show_kind { c_kind - 6.0 } else { c_size - 90.0 }, hr.bottom()))));
    }
    if show_kind {
        cells.push((SortCol::Kind, "Tür", Rect::from_min_max(Pos2::new(c_kind - 6.0, hr.top()), Pos2::new(c_size - 90.0, hr.bottom()))));
    }
    cells.push((SortCol::Size, "Boyut", Rect::from_min_max(Pos2::new(c_size - 90.0, hr.top()), Pos2::new(hr.right(), hr.bottom()))));
    for (col, label, r) in cells {
        crate::testkit::hot(format!("hdr:{label}"), r, true);
        let resp = ui.interact(r, hid(("hdr", pi, label)), Sense::click());
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(r.shrink2(vec2(0.0, 3.0)), 5.0, HOVER());
        }
        let (x, al) = match col {
            SortCol::Name => (c_name, Align2::LEFT_CENTER),
            SortCol::Date => (c_date, Align2::LEFT_CENTER),
            SortCol::Kind => (c_kind, Align2::LEFT_CENTER),
            SortCol::Size => (c_size, Align2::RIGHT_CENTER),
        };
        let active = tab.sort.0 == col;
        let rect = p.text(Pos2::new(x, hr.center().y), al, label, FontId::proportional(13.5), if active { TXT() } else { TXT_DIM() });
        if active {
            let g = if tab.sort.1 { ic::CHEV_D } else { "\u{E70E}" };
            let ax = if col == SortCol::Size { rect.left() - 12.0 } else { rect.right() + 12.0 };
            p.text(Pos2::new(ax, hr.center().y), Align2::CENTER_CENTER, g, icon_font(9.0), ACCENT());
        }
        if resp.clicked() {
            sh.actions.push(Action::Sort(pi, col));
        }
    }
    ui.painter().hline(hr.x_range(), hr.bottom(), Stroke::new(1.0, BORDER()));

    let n = tab.count();
    let mut sa = egui::ScrollArea::vertical().auto_shrink([false, false]);
    if let Some(y) = probe.or_else(|| scroll_target(tab, ROW_H, 1)) {
        sa = sa.vertical_scroll_offset(y);
    }
    let out = sa.show_rows(ui, ROW_H, n, |ui, range| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for i in range {
            let idx = tab.entry_at(i);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click_and_drag());
            let (name, dir, size, mtime, hidden) = {
                let e = &tab.entries[idx];
                (e.name.clone(), e.dir, e.size, e.mtime, e.hidden)
            };
            let selected = tab.sel.contains(&name);
            crate::testkit::hot(format!("row:{name}"), rect, true);
            let p = ui.painter();
            let inner = rect.shrink2(vec2(4.0, 1.0));
            if selected {
                p.rect_filled(inner, 8.0, if sh.focused { SELECT() } else { SELECT_INACTIVE() });
            } else {
                let h = anim(ui, resp.id.with("h"), resp.hovered());
                p.rect_filled(inner, 8.0, HOVER().gamma_multiply(h));
            }
            let cy = rect.center().y;
            let dim = if hidden || is_cut(sh, root, &name) { 0.5 } else { 1.0 };
            let ir = Rect::from_center_size(Pos2::new(c_name + 11.0, cy), vec2(22.0, 22.0));
            if let Some(t) = sh.icons.get(ctx, &icons::key_for(&name, dir)) {
                p.image(t.id(), ir, UV, Color32::WHITE.gamma_multiply(dim));
            }
            let name_rect = Rect::from_min_max(Pos2::new(c_name + 30.0, rect.top()), Pos2::new(name_end - 4.0, rect.bottom()));
            if tab.rename.as_ref().is_some_and(|r| r.orig == name) {
                rename_editor(ui, ctx, tab, name_rect.shrink2(vec2(0.0, 2.0)), sh);
            } else {
                let p = ui.painter();
                p.with_clip_rect(name_rect).text(Pos2::new(name_rect.left(), cy), Align2::LEFT_CENTER, &name, FontId::proportional(15.0), TXT().gamma_multiply(dim));
            }
            let p = ui.painter();
            if show_date {
                p.text(Pos2::new(c_date, cy), Align2::LEFT_CENTER, sys::fmt_time(mtime), FontId::proportional(14.0), TXT_DIM());
            }
            if show_kind {
                let kind = fsx::kind_of(&tab.entries[idx]);
                p.with_clip_rect(Rect::from_min_max(Pos2::new(c_kind, rect.top()), Pos2::new(c_size - 80.0, rect.bottom())))
                    .text(Pos2::new(c_kind, cy), Align2::LEFT_CENTER, kind, FontId::proportional(14.0), TXT_DIM());
            }
            if !dir {
                p.text(Pos2::new(c_size, cy), Align2::RIGHT_CENTER, fsx::fmt_size(size), FontId::proportional(14.0), TXT_DIM());
            }
            interact_item(ui, ctx, &resp, tab, idx, sh, root);
        }
    });
    tab.scroll_y = out.state.clamped_offset().y;
    tab.view_h = out.inner_rect.height();
    tab.cols = 1;
    tab.lay = (out.inner_rect, 0.0, ROW_H);
    crate::testkit::hot("listarea", out.inner_rect, true);
}

fn draw_grid(ui: &mut Ui, ctx: &egui::Context, tab: &mut Tab, sh: &mut Shared, root: &Path, large: bool) {
    // Simge boyutu ayarı: küçük / orta / büyük (büyükte küçük resimler daha belirgin).
    let (cw, ch, ipx) = if large {
        match sh.icon_scale {
            0 => (100.0, 98.0, 40.0),
            2 => (170.0, 164.0, 104.0),
            _ => (118.0, 112.0, 48.0),
        }
    } else {
        (260.0, 34.0, 22.0)
    };
    let aw = ui.available_width() - 14.0;
    let cols = ((aw / cw).floor() as usize).max(1);
    tab.cols = cols;
    let n = tab.count();
    let rows = n.div_ceil(cols);
    let mut sa = egui::ScrollArea::vertical().auto_shrink([false, false]);
    if let Some(y) = scroll_target(tab, ch, cols) {
        sa = sa.vertical_scroll_offset(y);
    }
    let out = sa.show_rows(ui, ch, rows, |ui, range| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for r in range {
            let (row_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ch), Sense::hover());
            for c in 0..cols {
                let pos = r * cols + c;
                if pos >= n {
                    break;
                }
                let idx = tab.entry_at(pos);
                let cell = Rect::from_min_size(row_rect.min + vec2(6.0 + c as f32 * cw, 0.0), vec2(cw - 4.0, ch - 2.0));
                let resp = ui.interact(cell, ui.scope_id().with(("cell", pos)), Sense::click_and_drag());
                let (name, dir, hidden) = {
                    let e = &tab.entries[idx];
                    (e.name.clone(), e.dir, e.hidden)
                };
                let selected = tab.sel.contains(&name);
                crate::testkit::hot(format!("row:{name}"), cell, true);
                let p = ui.painter();
                if selected {
                    p.rect_filled(cell, 10.0, if sh.focused { SELECT() } else { SELECT_INACTIVE() });
                } else {
                    let h = anim(ui, resp.id.with("h"), resp.hovered());
                    p.rect_filled(cell, 10.0, HOVER().gamma_multiply(h));
                }
                let dim = if hidden || is_cut(sh, root, &name) { 0.5 } else { 1.0 };
                let key = icons::key_for(&name, dir);
                let renaming = tab.rename.as_ref().is_some_and(|r| r.orig == name);
                let (ir, name_rect) = if large {
                    (Rect::from_center_size(Pos2::new(cell.center().x, cell.top() + 10.0 + ipx / 2.0), vec2(ipx, ipx)), Rect::from_min_max(Pos2::new(cell.left() + 4.0, cell.top() + ipx + 14.0), cell.right_bottom() - vec2(4.0, 2.0)))
                } else {
                    (Rect::from_center_size(Pos2::new(cell.left() + 18.0, cell.center().y), vec2(22.0, 22.0)), Rect::from_min_max(Pos2::new(cell.left() + 36.0, cell.top()), cell.right_bottom() - vec2(6.0, 0.0)))
                };
                let mut thumb_drawn = false;
                if large
                    && sh.thumbs_on
                    && !dir
                    && crate::thumbs::is_image(&name)
                    && let Some(t) = sh.thumbs.get(ctx, &root.join(&name))
                {
                    let [tw, th] = t.resolution();
                    let ts = vec2(tw as f32, th as f32);
                    let k = (ir.width() / ts.x).min(ir.height() / ts.y);
                    ui.painter().image(t.id(), Rect::from_center_size(ir.center(), ts * k), UV, Color32::WHITE.gamma_multiply(dim));
                    thumb_drawn = true;
                }
                if !thumb_drawn && let Some(t) = sh.icons.get(ctx, &key) {
                    ui.painter().image(t.id(), ir, UV, Color32::WHITE.gamma_multiply(dim));
                }
                if renaming {
                    rename_editor(ui, ctx, tab, if large { Rect::from_min_size(name_rect.min, vec2(name_rect.width(), 26.0)) } else { name_rect.shrink2(vec2(0.0, 3.0)) }, sh);
                } else if large {
                    let g = ui.painter().layout(name.clone(), FontId::proportional(13.5), TXT().gamma_multiply(dim), name_rect.width());
                    let w = g.size().x;
                    ui.painter().with_clip_rect(name_rect).galley(Pos2::new(name_rect.center().x - w / 2.0, name_rect.top()), g, TXT());
                } else {
                    ui.painter().with_clip_rect(name_rect).text(Pos2::new(name_rect.left(), cell.center().y), Align2::LEFT_CENTER, &name, FontId::proportional(15.0), TXT().gamma_multiply(dim));
                }
                interact_item(ui, ctx, &resp, tab, idx, sh, root);
            }
        }
    });
    tab.scroll_y = out.state.clamped_offset().y;
    tab.view_h = out.inner_rect.height();
    tab.lay = (out.inner_rect, cw, ch);
    crate::testkit::hot("listarea", out.inner_rect, true);
}

#[allow(dead_code)]
fn _theme_used() {
    let _ = theme::BG();
}

fn fmt_bytes(b: u64) -> String {
    let f = b as f64;
    if f >= 1073741824.0 {
        format!("{:.2} GB", f / 1073741824.0)
    } else if f >= 1048576.0 {
        format!("{:.1} MB", f / 1048576.0)
    } else if f >= 1024.0 {
        format!("{:.0} KB", f / 1024.0)
    } else {
        format!("{b} B")
    }
}

fn fmt_eta(s: f64) -> String {
    let s = s.round() as u64;
    if s >= 3600 { format!("{} sa {} dk", s / 3600, s % 3600 / 60) } else if s >= 60 { format!("{} dk {} sn", s / 60, s % 60) } else { format!("{s} sn") }
}

/// Açma/kapama anahtarı satırı: solda başlık (+ açıklama), sağda animasyonlu anahtar. Tüm satır tıklanabilir.
fn toggle_row(ui: &mut Ui, label: &str, sub: &str, on: &mut bool, enabled: bool) {
    let h = if sub.is_empty() { 40.0 } else { 52.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), if enabled { Sense::click() } else { Sense::hover() });
    let hv = anim(ui, resp.id.with("h"), resp.hovered() && enabled);
    let t = anim(ui, resp.id.with("on"), *on);
    let p = ui.painter();
    p.rect_filled(rect, 8.0, HOVER().gamma_multiply(hv * 0.6));
    let dim = if enabled { 1.0 } else { 0.4 };
    let ty = if sub.is_empty() { rect.center().y } else { rect.top() + 16.0 };
    p.text(Pos2::new(rect.left() + 12.0, ty), Align2::LEFT_CENTER, label, FontId::proportional(14.5), TXT().gamma_multiply(dim));
    if !sub.is_empty() {
        p.text(Pos2::new(rect.left() + 12.0, rect.top() + 35.0), Align2::LEFT_CENTER, sub, FontId::proportional(12.0), TXT_DIM().gamma_multiply(dim));
    }
    let sw = Rect::from_center_size(Pos2::new(rect.right() - 36.0, rect.center().y), vec2(40.0, 22.0));
    crate::testkit::hot(format!("set:{label}"), rect, enabled);
    p.rect_filled(sw, 11.0, mix(BORDER(), ACCENT(), t).gamma_multiply(dim));
    p.circle_filled(Pos2::new(sw.left() + 11.0 + t * 18.0, sw.center().y), 8.0, mix(TXT_DIM(), BG(), t));
    focus_ring(ui, rect, 8.0, &resp);
    if resp.clicked() && enabled {
        *on = !*on;
    }
}

/// Segmentli seçim: yan yana düğmeler, seçili olan vurgulu.
fn segmented<T: PartialEq + Copy>(ui: &mut Ui, opts: &[(T, &str)], cur: &mut T) {
    let total: f32 = opts.len() as f32 * 84.0 + 8.0;
    let (track, _) = ui.allocate_exact_size(vec2(total, 40.0), Sense::hover());
    ui.painter().rect_filled(track, 10.0, BG());
    for (i, (v, l)) in opts.iter().enumerate() {
        let r = Rect::from_min_size(track.min + vec2(4.0 + i as f32 * 84.0, 4.0), vec2(84.0, 32.0));
        let resp = ui.interact(r, hid(("seg", *l)), Sense::click());
        crate::testkit::hot(format!("set:{l}"), r, true);
        let a = anim(ui, resp.id.with("a"), *cur == *v);
        let h = anim(ui, resp.id.with("h"), resp.hovered());
        let p = ui.painter();
        p.rect_filled(r, 8.0, HOVER().gamma_multiply(h * (1.0 - a)));
        p.rect_filled(r, 8.0, SELECT().gamma_multiply(a));
        p.text(r.center(), Align2::CENTER_CENTER, *l, FontId::proportional(14.0), mix(mix(TXT_DIM(), TXT(), h), ACCENT(), a));
        focus_ring(ui, r, 8.0, &resp);
        if resp.clicked() {
            *cur = *v;
        }
    }
}

fn settings_card(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new(title).size(12.0).color(TXT_DIM()).strong());
    ui.add_space(4.0);
    egui::Frame::NONE.fill(PANEL()).corner_radius(12.0).stroke(Stroke::new(1.0, BORDER())).inner_margin(Margin::same(8)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        body(ui);
    });
}

impl App {
    /// Ayarlar penceresi: tema, simge boyutu, küçük resimler, animasyon, cam efekti, bilgi göstergesi.
    pub fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            self.integ = None;
            return;
        }
        let before = self.settings.clone();
        let mut s = before.clone();
        let mut open = true;
        let mica = crate::winapi::mica_supported();
        let mut hidden = self.show_hidden;
        let exe = std::env::current_exe().unwrap_or_default();
        let ist = *self.integ.get_or_insert_with(|| crate::integration::status(&crate::integration::Root::live(), &exe));
        let mut integ_on = ist != crate::integration::Status::Off;
        egui::Window::new("Ayarlar")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .fixed_size(vec2(440.0, (ctx.content_rect().height() - 72.0).clamp(200.0, 700.0)))
            .frame(egui::Frame::NONE.fill(SURFACE()).corner_radius(16.0).stroke(Stroke::new(1.0, BORDER())).inner_margin(Margin::same(20)).shadow(ctx.global_style().visuals.window_shadow))
            .show(ctx, |ui| {
              egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(400.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Ayarlar").size(20.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_btn(ui, ic::CLOSE, "Ayarları kapat", true, false) {
                            open = false;
                        }
                    });
                });
                settings_card(ui, "GÖRÜNÜM", |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        ui.label("Tema");
                    });
                    segmented(ui, &[(crate::config::ThemePref::Dark, "Koyu"), (crate::config::ThemePref::Light, "Açık"), (crate::config::ThemePref::System, "Sistem")], &mut s.theme);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        ui.label("Simge boyutu (Simgeler görünümü)");
                    });
                    segmented(ui, &[(0u8, "Küçük"), (1, "Orta"), (2, "Büyük")], &mut s.icon_scale);
                    toggle_row(ui, "Resimler için küçük önizleme göster", "", &mut s.thumbnails, true);
                    toggle_row(ui, "Animasyonlar", "Geçişler 140 ms; kapatınca anında", &mut s.animations, true);
                });
                settings_card(ui, "DOSYALAR", |ui| {
                    toggle_row(ui, "Gizli dosyaları göster", "", &mut hidden, true);
                    toggle_row(ui, "Ana sayfada son kullanılanları gizle", "", &mut s.hide_recents, true);
                });
                settings_card(ui, "WINDOWS", |ui| {
                    let sub = match ist {
                        crate::integration::Status::Off => "Klasör ve diskleri NoxPath ile açar; kapatınca tamamen geri alınır",
                        crate::integration::Status::On => "Etkin; kapatınca önceki durum geri yüklenir",
                        crate::integration::Status::Stale => "Uygulama yolu değişmiş; kapatıp yeniden etkinleştirin",
                        crate::integration::Status::Partial => "Eksik kayıt; kapatıp yeniden etkinleştirin",
                    };
                    toggle_row(ui, "Varsayılan klasör yöneticisi", sub, &mut integ_on, true);
                });
                settings_card(ui, "GELİŞMİŞ", |ui| {
                    let sub = if mica { "Yarı saydam yüzey ve hafif bulanıklık; yeniden başlatınca uygulanır" } else { "Bu Windows sürümünde desteklenmiyor; mat siyah tema kullanılır" };
                    toggle_row(ui, "Cam efekti", sub, &mut s.glass, mica);
                    toggle_row(ui, "RAM ve performans bilgisini göster", "Durum çubuğunda bellek ve kare süresi", &mut s.show_stats, true);
                });
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Ayarlar yalnızca kullanıcı klasörüne (%APPDATA%\\NoxPath) kaydedilir.").color(TXT_DIM()).size(12.0));
              });
            });
        if hidden != self.show_hidden {
            self.actions.push(Action::ToggleHidden);
        }
        if s != before {
            if s.thumbnails != before.thumbnails {
                self.thumbs.clear();
            }
            self.settings = s;
            self.settings.save();
        }
        if integ_on != (ist != crate::integration::Status::Off) {
            if integ_on {
                self.confirm_integ = true; // onay olmadan etkinleştirilmez
            } else {
                match crate::integration::disable(&crate::integration::Root::live()) {
                    Ok(()) => self.say("Varsayılan klasör yöneticisi kapatıldı; eski ayarlar geri yüklendi", false),
                    Err(e) => self.say(format!("Geri alınamadı: {e}"), true),
                }
                self.integ = None;
            }
        }
        if !open {
            self.settings_open = false;
        }
    }
}
