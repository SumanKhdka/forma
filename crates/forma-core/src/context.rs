use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

/// Where results are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum OutputSpot {
    #[default]
    Alongside,
    Downloads,
    Desktop,
    Custom,
}

/// Compression strength presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Squeeze {
    Light,
    #[default]
    Medium,
    Strong,
}

impl Squeeze {
    pub fn picture_quality(self) -> u8 {
        match self {
            Squeeze::Light => 80,
            Squeeze::Medium => 65,
            Squeeze::Strong => 45,
        }
    }
    pub fn video_crf(self) -> u8 {
        match self {
            Squeeze::Light => 24,
            Squeeze::Medium => 28,
            Squeeze::Strong => 33,
        }
    }
    pub fn audio_kbps(self) -> u32 {
        match self {
            Squeeze::Light => 192,
            Squeeze::Medium => 128,
            Squeeze::Strong => 80,
        }
    }
}

/// Settings the engines need. The shell persists the full settings and passes this subset.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub output_spot: OutputSpot,
    pub custom_folder: Option<PathBuf>,
    /// 1–100, used for JPEG/WebP/AVIF/HEIC output.
    pub quality: u8,
    pub squeeze: Squeeze,
    pub ffmpeg_path: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            output_spot: OutputSpot::Alongside,
            custom_folder: None,
            quality: 85,
            squeeze: Squeeze::Medium,
            ffmpeg_path: None,
        }
    }
}

impl Settings {
    pub fn folder_for(&self, source: &Path) -> PathBuf {
        let beside = || {
            source
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        };
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        match self.output_spot {
            OutputSpot::Alongside => beside(),
            OutputSpot::Downloads => home
                .map(|h| h.join("Downloads"))
                .filter(|p| p.is_dir())
                .unwrap_or_else(beside),
            OutputSpot::Desktop => home
                .map(|h| h.join("Desktop"))
                .filter(|p| p.is_dir())
                .unwrap_or_else(beside),
            OutputSpot::Custom => self
                .custom_folder
                .clone()
                .filter(|p| p.is_dir())
                .unwrap_or_else(beside),
        }
    }
}

type ProgressFn = dyn Fn(f64) + Send + Sync;

/// Everything an engine call needs besides its inputs: settings, progress and cancellation.
#[derive(Clone)]
pub struct Ctx {
    pub settings: Arc<Settings>,
    pub cancel: CancellationToken,
    progress: Arc<ProgressFn>,
}

impl Ctx {
    pub fn new(
        settings: Settings,
        cancel: CancellationToken,
        progress: impl Fn(f64) + Send + Sync + 'static,
    ) -> Self {
        Ctx {
            settings: Arc::new(settings),
            cancel,
            progress: Arc::new(progress),
        }
    }

    /// A context with default settings and no progress reporting, for tests and scripts.
    pub fn quiet() -> Self {
        Ctx::new(Settings::default(), CancellationToken::new(), |_| {})
    }

    pub fn progress(&self, fraction: f64) {
        (self.progress)(fraction.clamp(0.0, 1.0));
    }

    /// Maps a sub-step's 0…1 progress into `[start, start + span]` of the whole.
    pub fn scaled(&self, start: f64, span: f64) -> Ctx {
        let parent = self.progress.clone();
        Ctx {
            settings: self.settings.clone(),
            cancel: self.cancel.clone(),
            progress: Arc::new(move |p| parent((start + p * span).clamp(0.0, 1.0))),
        }
    }

    pub fn check(&self) -> Result<()> {
        if self.cancel.is_cancelled() {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }

    /// A non-clobbering output path next to (or for) `source`.
    pub fn output(&self, source: &Path, suffix: &str, ext: &str) -> PathBuf {
        crate::files::claim(
            &self.settings.folder_for(source),
            &crate::files::stem(source),
            suffix,
            ext,
        )
    }

    pub fn output_folder(&self, source: &Path, suffix: &str) -> Result<PathBuf> {
        crate::files::claim_folder(
            &self.settings.folder_for(source),
            &format!("{} {suffix}", crate::files::stem(source)),
        )
    }
}
