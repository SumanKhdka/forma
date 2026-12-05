//! The tools and quick actions offered for a selection. Shared by the wheel and the main window.

use crate::{Family, Format};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Takes {
    One,
    Several,
    Any,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub id: &'static str,
    pub name: &'static str,
    pub short: &'static str,
    pub group: &'static str,
    pub summary: &'static str,
    pub families: &'static [Family],
    pub takes: Takes,
    pub pdf_only: bool,
    pub uses_ffmpeg: bool,
}

const ALL: &[Family] = &[Family::Picture, Family::Movie, Family::Sound, Family::Page];
const PIC: &[Family] = &[Family::Picture];
const MOV: &[Family] = &[Family::Movie];
const SND: &[Family] = &[Family::Sound];
const PDF: &[Family] = &[Family::Page];

macro_rules! tool {
    ($id:literal, $name:literal, $short:literal, $group:literal, $fam:expr, $takes:ident, $summary:literal $(, $flag:ident)*) => {
        Tool { id: $id, name: $name, short: $short, group: $group, summary: $summary, families: $fam, takes: Takes::$takes,
               pdf_only: tool!(@has pdf $($flag)*), uses_ffmpeg: tool!(@has ffmpeg $($flag)*) }
    };
    (@has $want:ident) => { false };
    (@has pdf pdf $($rest:ident)*) => { true };
    (@has ffmpeg ffmpeg $($rest:ident)*) => { true };
    (@has $want:ident $other:ident $($rest:ident)*) => { tool!(@has $want $($rest)*) };
}

pub const TOOLS: &[Tool] = &[
    tool!(
        "compress",
        "Compress",
        "SHRINK",
        "Any file",
        ALL,
        Any,
        "Smaller pictures, videos, audio and PDFs."
    ),
    tool!(
        "metadata",
        "Metadata",
        "INFO",
        "Any file",
        ALL,
        Any,
        "See details, edit tags, or strip location and camera data."
    ),
    tool!(
        "tune",
        "Adjust photo",
        "ADJUST",
        "Pictures",
        PIC,
        One,
        "Brightness, contrast, colour, warmth and sharpness."
    ),
    tool!(
        "backdrop",
        "Add background",
        "FRAME",
        "Pictures",
        PIC,
        One,
        "Padding, rounded corners and a soft shadow."
    ),
    tool!(
        "cropPicture",
        "Crop image",
        "CROP",
        "Pictures",
        PIC,
        One,
        "Cut a picture down to the part that matters."
    ),
    tool!(
        "redactPicture",
        "Redact image",
        "REDACT",
        "Pictures",
        PIC,
        One,
        "Blur, pixelate or black out areas."
    ),
    tool!(
        "resize",
        "Resize images",
        "RESIZE",
        "Pictures",
        PIC,
        Any,
        "Exact sizes or a percentage, for many at once."
    ),
    tool!(
        "rotate",
        "Rotate & flip",
        "ROTATE",
        "Pictures",
        PIC,
        Any,
        "Quarter turns and mirror images."
    ),
    tool!(
        "imagesToPdf",
        "Images to PDF",
        "PDF",
        "Pictures",
        PIC,
        Any,
        "One page per picture, in the order you choose."
    ),
    tool!(
        "collage",
        "Collage",
        "COLLAGE",
        "Pictures",
        PIC,
        Several,
        "Lay pictures out in a tidy grid."
    ),
    tool!(
        "trimVideo",
        "Trim video",
        "TRIM",
        "Video",
        MOV,
        One,
        "Keep just the part you need, with fades.",
        ffmpeg
    ),
    tool!(
        "cropVideo",
        "Crop video",
        "CROP",
        "Video",
        MOV,
        One,
        "Cut the frame down to a region.",
        ffmpeg
    ),
    tool!(
        "speed",
        "Change speed",
        "SPEED",
        "Video",
        MOV,
        One,
        "Slow motion or time-lapse, with pitch-kept audio.",
        ffmpeg
    ),
    tool!(
        "join",
        "Join videos",
        "JOIN",
        "Video",
        MOV,
        Several,
        "Play several clips one after another.",
        ffmpeg
    ),
    tool!(
        "frames",
        "Export frames",
        "FRAMES",
        "Video",
        MOV,
        One,
        "Save stills at a steady interval.",
        ffmpeg
    ),
    tool!(
        "splitVideo",
        "Split video",
        "SPLIT",
        "Video",
        MOV,
        One,
        "Cut into equal parts or at chosen times.",
        ffmpeg
    ),
    tool!(
        "redactVideo",
        "Redact video",
        "REDACT",
        "Video",
        MOV,
        One,
        "Hide faces, plates or screens.",
        ffmpeg
    ),
    tool!(
        "normalize",
        "Normalise loudness",
        "LEVEL",
        "Audio",
        SND,
        Any,
        "Even out volume to a broadcast target.",
        ffmpeg
    ),
    tool!(
        "visualize",
        "Audio to video",
        "VISUAL",
        "Audio",
        SND,
        One,
        "A waveform or spectrum video for sharing.",
        ffmpeg
    ),
    tool!(
        "trimAudio",
        "Trim audio",
        "TRIM",
        "Audio",
        SND,
        One,
        "Keep just the part you need, with fades.",
        ffmpeg
    ),
    tool!(
        "channels",
        "Channels",
        "CHANNELS",
        "Audio",
        SND,
        Any,
        "Mono, stereo, one side, or swap sides.",
        ffmpeg
    ),
    tool!(
        "bleep",
        "Bleep audio",
        "BLEEP",
        "Audio",
        SND,
        One,
        "Silence or beep over chosen moments.",
        ffmpeg
    ),
    tool!(
        "markupPdf",
        "Mark up PDF",
        "MARKUP",
        "PDF",
        PDF,
        One,
        "Highlight, draw, add text or white out.",
        pdf
    ),
    tool!(
        "mergePdf",
        "Merge PDFs",
        "MERGE",
        "PDF",
        PDF,
        Any,
        "Combine PDFs into one document.",
        pdf
    ),
    tool!(
        "pagesPdf",
        "Arrange pages",
        "PAGES",
        "PDF",
        PDF,
        One,
        "Reorder, rotate and remove pages.",
        pdf
    ),
    tool!(
        "splitPdf",
        "Split PDF",
        "SPLIT",
        "PDF",
        PDF,
        One,
        "One file per page or per range.",
        pdf
    ),
];

/// Tools a picture tool would damage by flattening animation.
const GIF_SAFE: &[&str] = &[
    "compress",
    "metadata",
    "resize",
    "rotate",
    "imagesToPdf",
    "collage",
];

impl Tool {
    pub fn get(id: &str) -> Option<&'static Tool> {
        TOOLS.iter().find(|t| t.id == id)
    }

    pub fn fits(&self, formats: &[Format]) -> bool {
        let Some(first) = formats.first() else {
            return false;
        };
        let family = first.family();
        if !formats.iter().all(|f| f.family() == family) || !self.families.contains(&family) {
            return false;
        }
        if family == Family::Page && !formats.iter().all(|f| *f == Format::Pdf) {
            return false;
        }
        if formats.contains(&Format::Gif) && !GIF_SAFE.contains(&self.id) {
            return false;
        }
        // Metadata has nothing to do for SVG.
        if self.id == "metadata" && formats.contains(&Format::Svg) {
            return false;
        }
        match self.takes {
            Takes::One => formats.len() == 1,
            Takes::Several => formats.len() >= 2,
            Takes::Any => true,
        }
    }

    pub fn available(files: &[PathBuf]) -> Vec<&'static Tool> {
        let formats: Vec<Format> = files.iter().filter_map(|f| Format::detect(f)).collect();
        if formats.len() != files.len() {
            return Vec::new();
        }
        TOOLS.iter().filter(|t| t.fits(&formats)).collect()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct QuickAction {
    pub id: &'static str,
    pub name: &'static str,
    pub short: &'static str,
}

pub const ACTIONS: &[QuickAction] = &[
    QuickAction {
        id: "reveal",
        name: "Show in folder",
        short: "REVEAL",
    },
    QuickAction {
        id: "copyFiles",
        name: "Copy files",
        short: "COPY",
    },
    QuickAction {
        id: "copyPaths",
        name: "Copy paths",
        short: "PATHS",
    },
    QuickAction {
        id: "duplicate",
        name: "Duplicate",
        short: "DUPLICATE",
    },
    QuickAction {
        id: "checksum",
        name: "SHA-256",
        short: "SHA-256",
    },
    QuickAction {
        id: "zip",
        name: "Make ZIP",
        short: "ZIP",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn availability() {
        let ids = |names: &[&str]| -> Vec<&str> {
            Tool::available(&names.iter().map(PathBuf::from).collect::<Vec<_>>())
                .iter()
                .map(|t| t.id)
                .collect()
        };
        assert!(ids(&["a.jpg"]).contains(&"cropPicture"));
        assert!(!ids(&["a.jpg", "b.png"]).contains(&"cropPicture"));
        assert!(ids(&["a.jpg", "b.png"]).contains(&"collage"));
        assert!(!ids(&["a.gif"]).contains(&"tune"));
        assert!(ids(&["a.pdf"]).contains(&"markupPdf"));
        assert!(!ids(&["a.docx"]).contains(&"markupPdf"));
        assert!(ids(&["a.jpg", "b.mp4"]).is_empty());
        assert_eq!(TOOLS.len(), 26);
        assert!(Tool::get("join").unwrap().uses_ffmpeg && !Tool::get("join").unwrap().pdf_only);
    }
}
