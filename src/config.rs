//! Kullanıcı ayarları: yalnızca %APPDATA%\NoxPath içine yazılır (sistem ayarlarına dokunulmaz).
use std::path::PathBuf;

fn dir() -> Option<PathBuf> {
    // Testler gerçek kullanıcı ayarlarına dokunmasın diye ayrı klasör verilebilir.
    #[cfg(feature = "testkit")]
    if let Some(d) = std::env::var_os("FE_CONFIG_DIR") {
        return Some(PathBuf::from(d));
    }
    let appdata = PathBuf::from(std::env::var_os("APPDATA")?);
    let new = appdata.join("NoxPath");
    // Eski adla (FastExplorer) kullanılmış ayarlar ilk açılışta bir kez kopyalanır; eski klasöre dokunulmaz.
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        migrate_legacy_files(&appdata.join("FastExplorer"), &new);
    });
    Some(new)
}

/// Eski klasörden yalnızca bilinen ayar dosyalarını kopyalar; hedefte var olan dosyanın üzerine yazmaz. Kopyalanan sayısını döndürür.
pub fn migrate_legacy_files(from: &std::path::Path, to: &std::path::Path) -> usize {
    if !from.is_dir() {
        return 0;
    }
    let _ = std::fs::create_dir_all(to);
    ["settings.txt", "favorites.txt"].iter().filter(|n| from.join(n).is_file() && !to.join(n).exists() && std::fs::copy(from.join(n), to.join(n)).is_ok()).count()
}

pub fn load_favorites() -> Vec<PathBuf> {
    let Some(d) = dir() else { return vec![] };
    std::fs::read_to_string(d.join("favorites.txt"))
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).map(PathBuf::from).collect())
        .unwrap_or_default()
}

pub fn save_favorites(f: &[PathBuf]) {
    let Some(d) = dir() else { return };
    let _ = std::fs::create_dir_all(&d);
    let s: String = f.iter().map(|p| format!("{}\n", p.display())).collect();
    let _ = std::fs::write(d.join("favorites.txt"), s);
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ThemePref {
    Dark,
    Light,
    System,
}

/// Kullanıcı ayarları (settings.txt: anahtar=değer satırları).
#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub theme: ThemePref,
    pub hide_recents: bool,
    /// 0 küçük, 1 orta, 2 büyük
    pub icon_scale: u8,
    pub thumbnails: bool,
    pub show_hidden: bool,
    /// Windows 11 Mica arka plan efekti (yeniden başlatınca uygulanır).
    pub glass: bool,
    pub animations: bool,
    /// RAM ve kare süresi bilgisini göster.
    pub show_stats: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { theme: ThemePref::Dark, hide_recents: false, icon_scale: 1, thumbnails: true, show_hidden: false, glass: true, animations: true, show_stats: false }
    }
}

impl Settings {
    pub fn parse(s: &str) -> Settings {
        let mut c = Settings::default();
        for l in s.lines() {
            let Some((k, v)) = l.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "theme" => c.theme = match v { "light" => ThemePref::Light, "system" => ThemePref::System, _ => ThemePref::Dark },
                "hide_recents" => c.hide_recents = v == "true",
                "icon_scale" => c.icon_scale = v.parse().unwrap_or(1).min(2),
                "thumbnails" => c.thumbnails = v != "false",
                "show_hidden" => c.show_hidden = v == "true",
                "glass" => c.glass = v == "true",
                "animations" => c.animations = v != "false",
                "show_stats" => c.show_stats = v == "true",
                _ => {}
            }
        }
        c
    }

    pub fn to_text(&self) -> String {
        let t = match self.theme { ThemePref::Dark => "dark", ThemePref::Light => "light", ThemePref::System => "system" };
        format!("theme={t}\nhide_recents={}\nicon_scale={}\nthumbnails={}\nshow_hidden={}\nglass={}\nanimations={}\nshow_stats={}\n", self.hide_recents, self.icon_scale, self.thumbnails, self.show_hidden, self.glass, self.animations, self.show_stats)
    }

    pub fn load() -> Settings {
        let Some(d) = dir() else { return Settings::default() };
        std::fs::read_to_string(d.join("settings.txt")).map(|s| Settings::parse(&s)).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(d) = dir() else { return };
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(d.join("settings.txt"), self.to_text());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_garbage_tolerance() {
        let s = Settings { theme: ThemePref::System, hide_recents: true, icon_scale: 2, thumbnails: false, show_hidden: true, glass: true, animations: false, show_stats: true };
        assert_eq!(Settings::parse(&s.to_text()), s);
        assert_eq!(Settings::parse("çöp\n=\nicon_scale=99\ntheme=?"), Settings { icon_scale: 2, ..Settings::default() });
    }

    #[test]
    fn legacy_settings_are_copied_not_moved_and_never_overwrite() {
        let t = std::env::temp_dir().join(format!("nox_mig_{}", std::process::id()));
        let (from, to) = (t.join("old"), t.join("new"));
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("settings.txt"), "theme=light\n").unwrap();
        std::fs::write(from.join("favorites.txt"), "C:\\x\n").unwrap();
        std::fs::write(from.join("crash.log"), "x").unwrap();
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("settings.txt"), "theme=dark\n").unwrap();
        assert_eq!(migrate_legacy_files(&from, &to), 1);
        assert_eq!(std::fs::read_to_string(to.join("settings.txt")).unwrap(), "theme=dark\n");
        assert!(to.join("favorites.txt").is_file() && !to.join("crash.log").exists());
        assert!(from.join("settings.txt").is_file(), "eski dosya yerinde kalmalı");
        let _ = std::fs::remove_dir_all(&t);
    }
}
