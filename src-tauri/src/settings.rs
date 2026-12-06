//! App settings, stored as JSON in the platform config folder.

use forma_core::Settings as EngineSettings;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(flatten)]
    pub engine: EngineSettings,
    /// Open the wheel when a modifier is held during a file drag (macOS).
    pub gestures: bool,
    /// Bundle identifiers whose drags never open the wheel.
    pub excluded_apps: Vec<String>,
    /// Show the progress island while work runs.
    pub island: bool,
    /// Global shortcut for the wheel with the Finder selection.
    pub shortcut: String,
    /// Jobs run at once.
    pub parallel: usize,
    /// Show the main window when Forma starts.
    pub open_at_launch: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            engine: EngineSettings::default(),
            gestures: true,
            excluded_apps: Vec::new(),
            island: true,
            // ⌥⌘Space on macOS; Windows reserves most Win-key combinations.
            shortcut: if cfg!(target_os = "macos") {
                "Alt+Super+Space"
            } else {
                "Ctrl+Alt+Space"
            }
            .into(),
            parallel: std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 4))
                .unwrap_or(2),
            open_at_launch: true,
        }
    }
}

impl AppSettings {
    pub fn load(path: &PathBuf) -> AppSettings {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &PathBuf) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }
}
