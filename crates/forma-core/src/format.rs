use serde::{Deserialize, Serialize};
use std::path::Path;

/// Broad kinds of file. Tools and wheel modes are chosen per family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    Picture,
    Sound,
    Movie,
    Page,
    Caption,
}

/// Every format Forma reads or writes. The first extension is the one written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Jpg,
    Png,
    Heic,
    Webp,
    Avif,
    Tiff,
    Bmp,
    Gif,
    Ico,
    Svg,
    Mp3,
    M4a,
    Wav,
    Flac,
    Ogg,
    Opus,
    Aiff,
    Wma,
    Mp4,
    Mov,
    Mkv,
    Webm,
    Avi,
    Wmv,
    Pdf,
    Docx,
    Rtf,
    Txt,
    Md,
    Html,
    Srt,
    Vtt,
}

use Format::*;

impl Format {
    pub const ALL: [Format; 32] = [
        Jpg, Png, Heic, Webp, Avif, Tiff, Bmp, Gif, Ico, Svg, Mp3, M4a, Wav, Flac, Ogg, Opus, Aiff,
        Wma, Mp4, Mov, Mkv, Webm, Avi, Wmv, Pdf, Docx, Rtf, Txt, Md, Html, Srt, Vtt,
    ];

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Jpg => &["jpg", "jpeg", "jpe", "jfif"],
            Png => &["png"],
            Heic => &["heic", "heif"],
            Webp => &["webp"],
            Avif => &["avif"],
            Tiff => &["tiff", "tif"],
            Bmp => &["bmp"],
            Gif => &["gif"],
            Ico => &["ico"],
            Svg => &["svg"],
            Mp3 => &["mp3"],
            M4a => &["m4a", "aac", "m4b"],
            Wav => &["wav"],
            Flac => &["flac"],
            Ogg => &["ogg", "oga"],
            Opus => &["opus"],
            Aiff => &["aiff", "aif"],
            Wma => &["wma"],
            Mp4 => &["mp4", "m4v"],
            Mov => &["mov", "qt"],
            Mkv => &["mkv"],
            Webm => &["webm"],
            Avi => &["avi"],
            Wmv => &["wmv"],
            Pdf => &["pdf"],
            Docx => &["docx"],
            Rtf => &["rtf"],
            Txt => &["txt", "text", "log"],
            Md => &["md", "markdown"],
            Html => &["html", "htm"],
            Srt => &["srt"],
            Vtt => &["vtt"],
        }
    }

    pub fn ext(self) -> &'static str {
        self.extensions()[0]
    }

    pub fn label(self) -> &'static str {
        match self {
            Jpg => "JPEG",
            Png => "PNG",
            Heic => "HEIC",
            Webp => "WebP",
            Avif => "AVIF",
            Tiff => "TIFF",
            Bmp => "BMP",
            Gif => "GIF",
            Ico => "ICO",
            Svg => "SVG",
            Mp3 => "MP3",
            M4a => "M4A",
            Wav => "WAV",
            Flac => "FLAC",
            Ogg => "OGG",
            Opus => "Opus",
            Aiff => "AIFF",
            Wma => "WMA",
            Mp4 => "MP4",
            Mov => "MOV",
            Mkv => "MKV",
            Webm => "WebM",
            Avi => "AVI",
            Wmv => "WMV",
            Pdf => "PDF",
            Docx => "Word",
            Rtf => "RTF",
            Txt => "Text",
            Md => "Markdown",
            Html => "HTML",
            Srt => "SRT",
            Vtt => "VTT",
        }
    }

    pub fn family(self) -> Family {
        match self {
            Jpg | Png | Heic | Webp | Avif | Tiff | Bmp | Gif | Ico | Svg => Family::Picture,
            Mp3 | M4a | Wav | Flac | Ogg | Opus | Aiff | Wma => Family::Sound,
            Mp4 | Mov | Mkv | Webm | Avi | Wmv => Family::Movie,
            Pdf | Docx | Rtf | Txt | Md | Html => Family::Page,
            Srt | Vtt => Family::Caption,
        }
    }

    pub fn detect(path: &Path) -> Option<Format> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        Format::ALL
            .into_iter()
            .find(|f| f.extensions().contains(&ext.as_str()))
    }

    pub fn from_id(id: &str) -> Option<Format> {
        Format::ALL.into_iter().find(|f| f.ext() == id)
    }

    pub fn keeps_alpha(self) -> bool {
        matches!(self, Png | Heic | Webp | Avif | Tiff | Gif | Ico)
    }

    /// Conversion targets offered for this source. Every route has an engine behind it.
    pub fn targets(self) -> Vec<Format> {
        const PICTURES: [Format; 11] = [Jpg, Png, Heic, Webp, Avif, Tiff, Bmp, Gif, Ico, Pdf, Txt];
        const SOUNDS: [Format; 8] = [Mp3, M4a, Wav, Flac, Ogg, Opus, Aiff, Wma];
        const MOVIES: [Format; 10] = [Mp4, Mov, Mkv, Webm, Avi, Wmv, Gif, Mp3, M4a, Wav];
        let list: Vec<Format> = match self.family() {
            Family::Picture if self == Gif => {
                PICTURES.iter().copied().chain([Mp4, Webm, Mov]).collect()
            }
            Family::Picture => PICTURES.to_vec(),
            Family::Sound => SOUNDS.to_vec(),
            Family::Movie => MOVIES.to_vec(),
            Family::Caption => vec![Srt, Vtt, Txt],
            Family::Page => match self {
                Pdf => vec![Txt, Docx, Rtf, Html, Md, Png, Jpg],
                Docx => vec![Pdf, Txt, Rtf, Html, Md],
                Rtf => vec![Pdf, Docx, Txt, Html, Md],
                Txt => vec![Pdf, Docx, Rtf, Html, Png, Jpg],
                Md => vec![Html, Pdf, Docx, Rtf, Txt],
                Html => vec![Pdf, Docx, Rtf, Txt, Md],
                _ => vec![],
            },
        };
        list.into_iter().filter(|t| *t != self).collect()
    }

    /// Targets every input in a mixed selection supports.
    pub fn common_targets(sources: &[Format]) -> Vec<Format> {
        let Some(first) = sources.first() else {
            return vec![];
        };
        let mut common = first.targets();
        for s in &sources[1..] {
            let next = s.targets();
            common.retain(|t| next.contains(t));
        }
        common
    }

    pub fn route_count() -> usize {
        Format::ALL.iter().map(|f| f.targets().len()).sum()
    }
}

/// Describes a format for the UI.
#[derive(Debug, Clone, Serialize)]
pub struct FormatInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub family: Family,
    pub extensions: &'static [&'static str],
}

impl From<Format> for FormatInfo {
    fn from(f: Format) -> Self {
        FormatInfo {
            id: f.ext(),
            label: f.label(),
            family: f.family(),
            extensions: f.extensions(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_aliases_case_insensitively() {
        assert_eq!(Format::detect(Path::new("a/B.JPEG")), Some(Jpg));
        assert_eq!(Format::detect(Path::new("x.m4v")), Some(Mp4));
        assert_eq!(Format::detect(Path::new("noext")), None);
    }

    #[test]
    fn never_offers_self_as_target() {
        for f in Format::ALL {
            assert!(!f.targets().contains(&f), "{f:?}");
        }
    }

    #[test]
    fn mixed_selection_keeps_shared_targets_only() {
        let common = Format::common_targets(&[Png, Jpg]);
        assert!(!common.contains(&Png) && !common.contains(&Jpg) && common.contains(&Webp));
        assert!(Format::common_targets(&[Png, Mp3]).is_empty());
    }
}
