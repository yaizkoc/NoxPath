//! Arayüz etkileşim test düzeneği. Yalnızca `FE_TEST_SCRIPT` ve `FE_TEST_OUT` ortam değişkenleri
//! verilirse etkinleşir. Olayları işletim sistemine değil, egui'nin kendi giriş hattına enjekte eder;
//! bu yüzden başka hiçbir uygulamaya tıklama/tuş gönderilemez.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

thread_local! {
    static CUR: RefCell<HashMap<String, (Rect, bool)>> = RefCell::new(HashMap::new());
    static LAST: RefCell<HashMap<String, (Rect, bool)>> = RefCell::new(HashMap::new());
}

/// Çizim yardımcıları tıklanabilir öğeleri buraya kaydeder (test düzeneği kapalıysa maliyeti yok).
pub fn hot(name: impl Into<String>, rect: Rect, enabled: bool) {
    if ON.load(Ordering::Relaxed) {
        let n = name.into();
        CUR.with(|c| c.borrow_mut().insert(n, (rect, enabled)));
    }
}

fn find(name: &str) -> Option<(Rect, bool)> {
    LAST.with(|l| {
        let l = l.borrow();
        l.get(name).copied().or_else(|| l.iter().filter(|(k, _)| k.starts_with(name)).min_by_key(|(k, _)| k.len()).map(|(_, v)| *v)).or_else(|| l.iter().find(|(k, _)| k.contains(name)).map(|(_, v)| *v))
    })
}

enum Micro {
    Move(Pos2),
    Down(PointerButton),
    Up(PointerButton),
    Double(PointerButton),
    Sleep(u64),
    KeyDown(Key, #[allow(dead_code)] Option<char>),
    KeyUp(Key),
    Text(String),
    Wait(u32),
    Shot(String),
    Resize(f32, f32),
    SetMods(Modifiers),
}

pub struct Kit {
    steps: VecDeque<String>,
    micro: VecDeque<Micro>,
    mods: Modifiers,
    sent_mods: Modifiers,
    pos: Pos2,
    screen: Rect,
    out: PathBuf,
    log: String,
    pass: u32,
    fail: u32,
    done: bool,
    idle_frames: u32,
    frames: u64,
    t0: std::time::Instant,
    sleep_until: Option<std::time::Instant>,
    idle_wait: u32,
}

impl Kit {
    pub fn from_env() -> Option<Self> {
        let script = std::fs::read_to_string(std::env::var_os("FE_TEST_SCRIPT")?).ok()?;
        let out = PathBuf::from(std::env::var_os("FE_TEST_OUT")?);
        ON.store(true, Ordering::Relaxed);
        let steps = script.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        Some(Kit { steps, micro: VecDeque::new(), mods: Modifiers::NONE, sent_mods: Modifiers::NONE, pos: Pos2::ZERO, screen: Rect::EVERYTHING, out, log: String::new(), pass: 0, fail: 0, done: false, idle_frames: 0, frames: 0, t0: std::time::Instant::now(), sleep_until: None, idle_wait: 0 })
    }

    fn check(&mut self, ok: bool, what: String) {
        if ok {
            self.pass += 1;
            self.log += &format!("PASS {what}\n");
        } else {
            self.fail += 1;
            self.log += &format!("FAIL {what}\n");
        }
    }

    fn target(&self, tok: &[&str]) -> Option<(Pos2, usize)> {
        if let Some(n) = tok.first().and_then(|t| t.strip_prefix('@')) {
            // @ad boşluk içerebilir: '@' ile başlayan ilk jetondan sonraki, modifikatör olmayan jetonları birleştir.
            let mut name = n.to_string();
            let mut used = 1;
            for t in &tok[1..] {
                if matches!(*t, "ctrl" | "shift" | "alt") {
                    break;
                }
                name = format!("{name} {t}");
                used += 1;
            }
            let (r, _) = find(&name)?;
            Some((r.center(), used))
        } else {
            let x: f32 = tok.first()?.parse().ok()?;
            let y: f32 = tok.get(1)?.parse().ok()?;
            Some((Pos2::new(x, y), 2))
        }
    }

    fn mods_from(tok: &[&str]) -> Modifiers {
        let mut m = Modifiers::NONE;
        for t in tok {
            match *t {
                "ctrl" => {
                    m.ctrl = true;
                    m.command = true;
                }
                "shift" => m.shift = true,
                "alt" => m.alt = true,
                _ => {}
            }
        }
        m
    }

    fn finish(&mut self, ctx: &egui::Context) {
        self.log += &format!("SUMMARY pass={} fail={} frames={} sure={:.1}s ort_kare={:.1}ms\n", self.pass, self.fail, self.frames, self.t0.elapsed().as_secs_f64(), self.t0.elapsed().as_secs_f64() * 1000.0 / self.frames.max(1) as f64);
        let _ = std::fs::write(&self.out, &self.log);
        self.done = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Her karede bir adım ilerletir. `state` uygulama durumunun metin görüntüsüdür.
    pub fn drive(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput, state: &BTreeMap<String, String>) {
        if self.done {
            return;
        }
        self.frames += 1;
        LAST.with(|l| CUR.with(|c| *l.borrow_mut() = std::mem::take(&mut *c.borrow_mut())));
        ctx.request_repaint();
        // Gerçek fare/klavye olaylarını at: test yalnızca betiğin olaylarını görmeli.
        raw.events.retain(|e| {
            !matches!(
                e,
                Event::PointerMoved(_) | Event::PointerButton { .. } | Event::PointerGone | Event::MouseWheel { .. } | Event::Key { .. } | Event::Text(_) | Event::Copy | Event::Cut | Event::Paste(_) | Event::ModifiersChanged(_)
            )
        });
        // Pencere OS odağında olmasa da egui'ye odakta olduğunu bildir (odak çalmadan).
        raw.focused = true;
        if let Some(v) = raw.viewports.get_mut(&raw.viewport_id) {
            v.focused = Some(true);
        }
        if let Some(s) = raw.screen_rect {
            self.screen = s;
        }
        if self.sent_mods != self.mods {
            self.sent_mods = self.mods;
            raw.events.push(Event::ModifiersChanged(self.mods));
        }
        if let Some(m) = self.micro.pop_front() {
            match m {
                Micro::Move(p) => {
                    self.pos = p;
                    raw.events.push(Event::PointerMoved(p));
                }
                Micro::Down(b) => raw.events.push(Event::PointerButton { pos: self.pos, button: b, pressed: true, modifiers: self.mods }),
                Micro::Up(b) => raw.events.push(Event::PointerButton { pos: self.pos, button: b, pressed: false, modifiers: self.mods }),
                Micro::Sleep(ms) => {
                    let until = *self.sleep_until.get_or_insert_with(|| std::time::Instant::now() + std::time::Duration::from_millis(ms));
                    if std::time::Instant::now() < until {
                        self.micro.push_front(Micro::Sleep(ms));
                    } else {
                        self.sleep_until = None;
                    }
                }
                Micro::Double(b) => {
                    for pressed in [true, false, true, false] {
                        raw.events.push(Event::PointerButton { pos: self.pos, button: b, pressed, modifiers: self.mods });
                    }
                }
                Micro::KeyDown(k, _) => {
                    let (c, x, v) = (self.mods.command, k == Key::X, k == Key::V);
                    if c && k == Key::C {
                        raw.events.push(Event::Copy);
                    } else if c && x {
                        raw.events.push(Event::Cut);
                    } else if c && v {
                        raw.events.push(Event::Paste(String::new()));
                    } else {
                        raw.events.push(Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: self.mods });
                    }
                }
                Micro::KeyUp(k) => raw.events.push(Event::Key { key: k, physical_key: Some(k), pressed: false, repeat: false, modifiers: self.mods }),
                Micro::Text(t) => raw.events.push(Event::Text(t)),
                Micro::Wait(n) => {
                    if n > 1 {
                        self.micro.push_front(Micro::Wait(n - 1));
                    }
                }
                Micro::Shot(n) => {
                    ctx.request_screenshot(move |image| {
                        let rgba: Vec<u8> = image.pixels().iter().flat_map(|c| c.to_array()).collect();
                        if let Some(img) = image::RgbaImage::from_raw(image.width() as u32, image.height() as u32, rgba) {
                            let _ = img.save(&n);
                        }
                    });
                }
                Micro::SetMods(m) => self.mods = m,
                Micro::Resize(w, h) => ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h))),
            }
            return;
        }
        let Some(step) = self.steps.pop_front() else {
            self.finish(ctx);
            return;
        };
        let tok: Vec<&str> = step.split_whitespace().collect();
        let (cmd, rest) = (tok[0], &tok[1..]);
        self.log += &format!("> {step}\n");
        let _ = std::fs::write(&self.out, &self.log); // takılma olursa son adım görünsün
        match cmd {
            "click" | "rclick" | "mclick" | "dclick" => {
                let Some((p, used)) = self.target(rest) else {
                    self.check(false, format!("hedef bulunamadı: {step}"));
                    return;
                };
                let saved = self.mods;
                self.mods = Self::mods_from(&rest[used.min(rest.len())..]);
                let b = match cmd {
                    "rclick" => PointerButton::Secondary,
                    "mclick" => PointerButton::Middle,
                    _ => PointerButton::Primary,
                };
                if cmd == "dclick" {
                    self.micro.push_back(Micro::Sleep(350)); // egui üçlü-tıklama kuralını tetiklememek için
                }
                self.micro.push_back(Micro::Move(p));
                self.micro.push_back(Micro::Wait(4)); // üzerine gelme (hover) bir kare önce oturmalı
                if cmd == "dclick" {
                    self.micro.push_back(Micro::Double(b));
                } else {
                    self.micro.push_back(Micro::Down(b));
                    self.micro.push_back(Micro::Up(b));
                }
                self.micro.push_back(Micro::Wait(3));
                // Modifikatörler adım sonunda sıfırlanır (kuyruk bitince).
                self.mods_after(saved);
            }
            "down" | "up" | "move" => {
                let Some((p, used)) = self.target(rest) else {
                    self.check(false, format!("hedef bulunamadı: {step}"));
                    return;
                };
                let m = Self::mods_from(&rest[used.min(rest.len())..]);
                self.mods = m;
                match cmd {
                    "move" => {
                        // Sürüklemeyi gerçekçi kılmak için ara noktalar.
                        let a = self.pos;
                        for i in 1..=4 {
                            self.micro.push_back(Micro::Move(a + (p - a) * (i as f32 / 4.0)));
                        }
                    }
                    "down" => {
                        self.micro.push_back(Micro::Move(p));
                        self.micro.push_back(Micro::Down(PointerButton::Primary));
                    }
                    _ => {
                        self.micro.push_back(Micro::Move(p));
                        self.micro.push_back(Micro::Up(PointerButton::Primary));
                    }
                }
                self.micro.push_back(Micro::Wait(2));
            }
            "key" => {
                let Some(k) = rest.first().and_then(|n| Key::from_name(n)) else {
                    self.check(false, format!("bilinmeyen tuş: {step}"));
                    return;
                };
                self.mods = Self::mods_from(&rest[1..]);
                self.micro.push_back(Micro::KeyDown(k, None));
                self.micro.push_back(Micro::KeyUp(k));
                self.micro.push_back(Micro::Wait(3));
                self.mods_after(Modifiers::NONE);
            }
            "type" => {
                self.micro.push_back(Micro::Text(rest.join(" ")));
                self.micro.push_back(Micro::Wait(2));
            }
            "wait_idle" => {
                let idle = state.get("loading").is_some_and(|v| v == "false") && state.get("job").is_some_and(|v| v == "none");
                if idle {
                    self.idle_frames += 1;
                } else {
                    self.idle_frames = 0;
                }
                self.idle_wait += 1;
                if self.idle_frames < 6 && self.idle_wait < 900 {
                    self.steps.push_front(step.clone());
                    self.log.truncate(self.log.len() - step.len() - 3);
                } else {
                    self.check(self.idle_frames >= 6, "wait_idle zaman aşımı değil".into());
                    self.idle_frames = 0;
                    self.idle_wait = 0;
                }
            }
            "sleep" => self.micro.push_back(Micro::Sleep(rest.first().and_then(|n| n.parse().ok()).unwrap_or(100))),
            "wait" => self.micro.push_back(Micro::Wait(rest.first().and_then(|n| n.parse().ok()).unwrap_or(1))),
            "shot" => {
                self.micro.push_back(Micro::Wait(4));
                self.micro.push_back(Micro::Shot(rest.join(" ")));
                self.micro.push_back(Micro::Wait(6));
            }
            "resize" => {
                let w = rest.first().and_then(|n| n.parse().ok()).unwrap_or(1280.0);
                let h = rest.get(1).and_then(|n| n.parse().ok()).unwrap_or(780.0);
                self.micro.push_back(Micro::Resize(w, h));
                self.micro.push_back(Micro::Wait(8));
            }
            "expect" => {
                let (k, v) = (rest.first().copied().unwrap_or(""), rest[1.min(rest.len())..].join(" "));
                let got = state.get(k).cloned().unwrap_or_else(|| "<yok>".into());
                self.check(got == v, format!("{k} == '{v}' (gerçek: '{got}')"));
            }
            "expect_same" => {
                let (a, b) = (rest.first().copied().unwrap_or(""), rest.get(1).copied().unwrap_or(""));
                let (va, vb) = (state.get(a).cloned().unwrap_or_default(), state.get(b).cloned().unwrap_or_default());
                self.check(va == vb, format!("{a}({va}) == {b}({vb})"));
            }
            "expect_has" => {
                let (k, v) = (rest.first().copied().unwrap_or(""), rest[1.min(rest.len())..].join(" "));
                let got = state.get(k).cloned().unwrap_or_default();
                self.check(got.contains(&v), format!("{k} içerir '{v}' (gerçek: '{got}')"));
            }
            "expect_enabled" | "expect_visible" => {
                let want = rest.last().copied().unwrap_or("true") == "true";
                let name = rest[..rest.len().saturating_sub(usize::from(cmd == "expect_enabled" || rest.last().is_some_and(|l| *l == "true" || *l == "false")))].join(" ");
                let name = name.trim_start_matches('@').to_string();
                match find(&name) {
                    Some((r, en)) => self.check(if cmd == "expect_enabled" { en == want } else { self.screen.contains_rect(r) == want }, format!("{cmd} @{name} == {want} (etkin={en}, rect={r:?}, ekran={:?})", self.screen)),
                    None => self.check(cmd == "expect_visible" && !want, format!("{cmd} @{name}: öğe görünmüyor")),
                }
            }
            "exists" | "missing" => {
                let p = rest.join(" ");
                let e = std::path::Path::new(&p).exists();
                self.check(e == (cmd == "exists"), format!("{cmd} {p}"));
            }
            "filetext" => {
                let joined = rest.join(" ");
                let (p, want) = joined.split_once('|').unwrap_or((joined.as_str(), ""));
                let want = want.to_string();
                let got = std::fs::read_to_string(p).unwrap_or_default();
                self.check(got.trim() == want, format!("filetext {p} == '{want}' (gerçek '{}')", got.trim()));
            }
            "filehas" => {
                let joined = rest.join(" ");
                let (p, want) = joined.split_once('|').unwrap_or((joined.as_str(), ""));
                let got = std::fs::read_to_string(p).unwrap_or_default();
                self.check(got.lines().any(|l| l == want), format!("filehas {p} satırı '{want}' (gerçek '{}')", got.replace('\n', " ; ")));
            }
            "touch" => {
                // Dış değişiklik benzetimi: yalnızca geçici klasör altında dosya oluşturur.
                let p = rest.join(" ");
                let ok = std::path::Path::new(&p).starts_with(std::env::temp_dir()) && std::fs::write(&p, b"dis").is_ok();
                self.check(ok, format!("touch {p}"));
            }
            "ls" => {
                let p = rest.join(" ");
                let mut v: Vec<String> = std::fs::read_dir(&p).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
                v.sort();
                self.log += &format!("LS {p}: {}\n", v.join(", "));
            }
            "dump" => {
                self.log += &format!("STATE {state:?}\n");
            }
            "end" => self.finish(ctx),
            _ => self.check(false, format!("bilinmeyen komut: {step}")),
        }
    }

    /// Bekleme bittikten sonra modifikatörleri geri yükler.
    fn mods_after(&mut self, m: Modifiers) {
        self.micro.push_back(Micro::SetMods(m));
    }
}

/// Gerçek fare/klavye E2E testleri için: `FE_HOT_OUT` verilmişse öğe dikdörtgenleri (mantıksal nokta) o dosyaya yazılır.
/// Betik sürücüsünün aksine gerçek girdi olayları atılmaz.
pub fn dump_hot(ctx: &egui::Context) {
    thread_local! {
        static PREV: RefCell<String> = const { RefCell::new(String::new()) };
    }
    let Some(p) = std::env::var_os("FE_HOT_OUT") else { return };
    ON.store(true, Ordering::Relaxed);
    let snap = CUR.with(|c| std::mem::take(&mut *c.borrow_mut()));
    if snap.is_empty() {
        return;
    }
    let mut lines: Vec<String> = snap.iter().map(|(k, (r, _))| format!("{k}\t{}\t{}\t{}\t{}", r.min.x, r.min.y, r.max.x, r.max.y)).collect();
    let s = ctx.content_rect();
    lines.push(format!("_screen\t{}\t{}\t{}\t{}", s.min.x, s.min.y, s.max.x, s.max.y));
    lines.sort();
    let text = lines.join("\n");
    PREV.with(|prev| {
        if *prev.borrow() != text {
            let _ = std::fs::write(&p, &text);
            *prev.borrow_mut() = text;
        }
    });
}
