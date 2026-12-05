use std::path::Path;

/// Errors carry messages written to be shown to people as-is.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Message(String),
    #[error("Cancelled")]
    Cancelled,
    #[error(
        "This needs FFmpeg. Install it (for example `brew install ffmpeg`) or set its path in Settings."
    )]
    NeedsFfmpeg,
    #[error("PDF rendering isn't available: {0}")]
    NeedsPdfium(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn msg(text: impl Into<String>) -> Self {
        Error::Message(text.into())
    }

    pub fn unreadable(path: &Path) -> Self {
        Error::msg(format!("Couldn't read {}.", file_name(path)))
    }
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

macro_rules! from_display {
    ($($t:ty),* $(,)?) => {$(
        impl From<$t> for Error {
            fn from(e: $t) -> Self { Error::Message(e.to_string()) }
        }
    )*};
}

from_display!(
    image::ImageError,
    lopdf::Error,
    zip::result::ZipError,
    quick_xml::Error,
    serde_json::Error,
    std::string::FromUtf8Error,
);
