//! Preferences kept between two openings of the application.
use std::{fs, io, path::Path};

use serde::{Deserialize, Serialize};

/// Threads left to the user's other software by default. Same rule as the engine.
const SPARE: usize = 2;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    /// Chosen maximum. `None` follows the machine.
    pub max_threads: Option<usize>,
    /// Port of the last session. The interface storage depends on it.
    pub port: Option<u16>,
}

pub fn available_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

pub fn default_threads(available: usize) -> usize {
    available.saturating_sub(SPARE).max(1)
}

impl Settings {
    /// An unreadable file falls back to the defaults, it never blocks the opening.
    pub fn load(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let draft = path.with_extension("tmp");
        fs::write(&draft, serde_json::to_vec_pretty(self)?)?;
        fs::rename(draft, path)
    }

    /// Number given to the engine, on this machine.
    pub fn threads(&self, available: usize) -> usize {
        self.max_threads
            .map_or_else(|| default_threads(available), |n| n.clamp(1, available))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_spares_two_threads_and_a_choice_stays_within_the_machine() {
        for (available, expected) in [(1, 1), (2, 1), (3, 1), (4, 2), (22, 20)] {
            assert_eq!(Settings::default().threads(available), expected);
        }
        let chosen = Settings {
            max_threads: Some(16),
            ..Settings::default()
        };
        assert_eq!(chosen.threads(22), 16);
        // The same profile may be opened on a smaller machine.
        assert_eq!(chosen.threads(8), 8);
    }

    #[test]
    fn preferences_survive_a_restart_and_damage_restores_the_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sous-dossier/settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let settings = Settings {
            max_threads: Some(6),
            port: Some(40123),
        };
        settings.save(&path).unwrap();
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
        fs::write(&path, "{").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }
}
