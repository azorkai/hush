//! Appearance preferences, kept in a small text file next to the database.

use std::path::PathBuf;

use super::glass::Background;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];

    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::System => "System",
            ThemeChoice::Light => "Light",
            ThemeChoice::Dark => "Dark",
        }
    }

    fn key(self) -> &'static str {
        match self {
            ThemeChoice::System => "system",
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
        }
    }

    pub fn preference(self) -> egui::ThemePreference {
        match self {
            ThemeChoice::System => egui::ThemePreference::System,
            ThemeChoice::Light => egui::ThemePreference::Light,
            ThemeChoice::Dark => egui::ThemePreference::Dark,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefs {
    pub background: Background,
    pub theme: ThemeChoice,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { background: Background::Mist, theme: ThemeChoice::System }
    }
}

impl Prefs {
    pub fn parse(text: &str) -> Self {
        let mut prefs = Prefs::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            match key.trim() {
                "background" => {
                    if let Some(b) = Background::from_key(value.trim()) {
                        prefs.background = b;
                    }
                }
                "theme" => {
                    if let Some(t) = ThemeChoice::ALL.into_iter().find(|t| t.key() == value.trim()) {
                        prefs.theme = t;
                    }
                }
                _ => {}
            }
        }
        prefs
    }

    pub fn serialize(&self) -> String {
        format!("background={}\ntheme={}\n", self.background.key(), self.theme.key())
    }
}

/// Where preferences are stored, if anywhere (snapshots and tests keep them in memory).
pub struct PrefsFile(pub Option<PathBuf>);

impl PrefsFile {
    pub fn load(&self) -> Prefs {
        self.0
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| Prefs::parse(&t))
            .unwrap_or_default()
    }

    pub fn save(&self, prefs: &Prefs) {
        if let Some(path) = &self.0 {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Err(e) = std::fs::write(path, prefs.serialize()) {
                tracing::warn!(error = %e, "could not save appearance settings");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefs_round_trip_and_ignore_junk() {
        let p = Prefs { background: Background::Coast, theme: ThemeChoice::Dark };
        assert_eq!(Prefs::parse(&p.serialize()), p);
        assert_eq!(Prefs::parse("background=nope\nfoo\ntheme=light"), Prefs { theme: ThemeChoice::Light, ..Prefs::default() });
    }
}
