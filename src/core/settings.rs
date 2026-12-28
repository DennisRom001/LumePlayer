use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Screen {
    #[default]
    Window,
    Maximized,
    Fullscreen,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub volume: f64,
    pub muted: bool,
    pub screen: Screen,
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            volume: 100.0,
            muted: false,
            screen: Screen::Window,
            check_updates: true,
        }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_default()
            .join("app.lumeplayer.desktop")
            .join("settings.json")
    }

    /// Un archivo que falta o está dañado equivale a los valores iniciales.
    pub fn load(path: &Path) -> Self {
        let mut settings: Self = fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        settings.volume = settings.volume.clamp(0.0, 100.0);
        settings
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        // Primero aparte: un corte a mitad de la escritura no estropea lo guardado.
        let new = path.with_extension("json.tmp");
        fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        fs::rename(new, path)
    }

    /// Se fijan antes de iniciar mpv: aplicarlas después dejaría sonar un instante a todo volumen.
    pub fn options(&self) -> [(&'static str, String); 2] {
        [
            ("volume", self.volume.to_string()),
            ("mute", if self.muted { "yes" } else { "no" }.into()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_survives_damage() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nueva").join("settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let settings = Settings {
            volume: 35.0,
            muted: true,
            screen: Screen::Fullscreen,
            check_updates: false,
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
        fs::write(&path, r#"{"volume": 900}"#).unwrap();
        let partial = Settings::load(&path);
        assert!(partial.volume == 100.0 && partial.check_updates);
        fs::write(&path, "{roto").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }
}
