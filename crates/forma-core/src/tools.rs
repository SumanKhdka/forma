//! Every tool as one serialisable request, so the UI sends `{ "tool": "resize", ... }` and the
//! shell hands it to [`run`].

use crate::error::{Error, Result};
use crate::external::blocking;
use crate::media::{Channels, Visual};
use crate::pdf::{Mark, PageSize, Pick};
use crate::picture::{self, Backdrop, Collage, Redaction, Region, Resize, Tune, Turn};
use crate::{Ctx, Family, Format, files};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "tool",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToolRequest {
    // Any file
    Compress {
        files: Vec<PathBuf>,
        #[serde(default)]
        max_height: Option<u32>,
    },
    Metadata {
        files: Vec<PathBuf>,
        #[serde(default)]
        tags: BTreeMap<String, String>,
        #[serde(default = "yes")]
        strip: bool,
    },
    // Pictures
    Tune {
        files: Vec<PathBuf>,
        settings: Tune,
    },
    Backdrop {
        files: Vec<PathBuf>,
        settings: Backdrop,
    },
    CropPicture {
        file: PathBuf,
        region: Region,
    },
    RedactPicture {
        file: PathBuf,
        regions: Vec<Region>,
        #[serde(default)]
        style: Redaction,
    },
    Resize {
        files: Vec<PathBuf>,
        settings: Resize,
    },
    Rotate {
        files: Vec<PathBuf>,
        turn: Turn,
    },
    ImagesToPdf {
        files: Vec<PathBuf>,
        #[serde(default)]
        page_size: PageSize,
        #[serde(default)]
        margin: f64,
    },
    Collage {
        files: Vec<PathBuf>,
        settings: Collage,
        #[serde(default = "png")]
        format: Format,
    },
    // Video
    TrimVideo {
        file: PathBuf,
        start: f64,
        end: f64,
        #[serde(default)]
        fade_in: f64,
        #[serde(default)]
        fade_out: f64,
    },
    CropVideo {
        file: PathBuf,
        region: Region,
    },
    Speed {
        file: PathBuf,
        factor: f64,
        #[serde(default = "yes")]
        keep_audio: bool,
    },
    Join {
        files: Vec<PathBuf>,
    },
    Frames {
        file: PathBuf,
        every: f64,
        #[serde(default = "png")]
        format: Format,
    },
    SplitVideo {
        file: PathBuf,
        #[serde(default)]
        cuts: Vec<f64>,
        #[serde(default)]
        parts: Option<usize>,
    },
    RedactVideo {
        file: PathBuf,
        regions: Vec<Region>,
        #[serde(default)]
        style: Redaction,
        #[serde(default)]
        window: Option<(f64, f64)>,
    },
    // Audio
    Normalize {
        files: Vec<PathBuf>,
        #[serde(default = "loudness")]
        loudness: f64,
    },
    Visualize {
        file: PathBuf,
        style: Visual,
        color: String,
        width: u32,
        height: u32,
    },
    TrimAudio {
        file: PathBuf,
        start: f64,
        end: f64,
        #[serde(default)]
        fade_in: f64,
        #[serde(default)]
        fade_out: f64,
    },
    Channels {
        files: Vec<PathBuf>,
        mode: Channels,
    },
    Bleep {
        file: PathBuf,
        ranges: Vec<(f64, f64)>,
        #[serde(default = "yes")]
        tone: bool,
    },
    // PDF
    MarkupPdf {
        file: PathBuf,
        marks: Vec<Mark>,
    },
    MergePdf {
        files: Vec<PathBuf>,
    },
    PagesPdf {
        files: Vec<PathBuf>,
        picks: Vec<Pick>,
    },
    SplitPdf {
        file: PathBuf,
        #[serde(default)]
        ranges: String,
    },
    // Quick actions
    Duplicate {
        files: Vec<PathBuf>,
    },
    Checksum {
        files: Vec<PathBuf>,
    },
    Zip {
        files: Vec<PathBuf>,
    },
}

fn yes() -> bool {
    true
}
fn png() -> Format {
    Format::Png
}
fn loudness() -> f64 {
    -16.0
}

/// What a tool produced: files to show, and optionally text (checksums) to copy.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Outcome {
    pub outputs: Vec<PathBuf>,
    pub text: Option<String>,
}

impl From<Vec<PathBuf>> for Outcome {
    fn from(outputs: Vec<PathBuf>) -> Self {
        Outcome {
            outputs,
            text: None,
        }
    }
}

impl ToolRequest {
    pub fn id(&self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v["tool"].as_str().map(str::to_string))
            .unwrap_or_default()
    }

    /// Every input file, for showing in the activity list.
    pub fn inputs(&self) -> Vec<PathBuf> {
        use ToolRequest::*;
        match self {
            Compress { files, .. }
            | Metadata { files, .. }
            | Tune { files, .. }
            | Backdrop { files, .. }
            | Resize { files, .. }
            | Rotate { files, .. }
            | ImagesToPdf { files, .. }
            | Collage { files, .. }
            | Join { files }
            | Normalize { files, .. }
            | Channels { files, .. }
            | MergePdf { files }
            | PagesPdf { files, .. }
            | Duplicate { files }
            | Checksum { files }
            | Zip { files } => files.clone(),
            CropPicture { file, .. }
            | RedactPicture { file, .. }
            | TrimVideo { file, .. }
            | CropVideo { file, .. }
            | Speed { file, .. }
            | Frames { file, .. }
            | SplitVideo { file, .. }
            | RedactVideo { file, .. }
            | Visualize { file, .. }
            | TrimAudio { file, .. }
            | Bleep { file, .. }
            | MarkupPdf { file, .. }
            | SplitPdf { file, .. } => vec![file.clone()],
        }
    }

    pub fn title(&self) -> &'static str {
        use ToolRequest::*;
        match self {
            Compress { .. } => "Compress",
            Metadata { .. } => "Metadata",
            Tune { .. } => "Adjust",
            Backdrop { .. } => "Backdrop",
            CropPicture { .. } => "Crop",
            RedactPicture { .. } => "Redact",
            Resize { .. } => "Resize",
            Rotate { .. } => "Rotate",
            ImagesToPdf { .. } => "Pictures to PDF",
            Collage { .. } => "Collage",
            TrimVideo { .. } => "Trim",
            CropVideo { .. } => "Crop video",
            Speed { .. } => "Speed",
            Join { .. } => "Join",
            Frames { .. } => "Frames",
            SplitVideo { .. } => "Split",
            RedactVideo { .. } => "Redact video",
            Normalize { .. } => "Normalise",
            Visualize { .. } => "Visualise",
            TrimAudio { .. } => "Trim audio",
            Channels { .. } => "Channels",
            Bleep { .. } => "Bleep",
            MarkupPdf { .. } => "Mark up",
            MergePdf { .. } => "Merge PDFs",
            PagesPdf { .. } => "Arrange pages",
            SplitPdf { .. } => "Split PDF",
            Duplicate { .. } => "Duplicate",
            Checksum { .. } => "Checksum",
            Zip { .. } => "Zip",
        }
    }
}

fn need(files: &[PathBuf], family: Family, what: &str) -> Result<()> {
    if files.is_empty() {
        return Err(Error::msg(format!("Add {what} first.")));
    }
    for f in files {
        if Format::detect(f).map(|x| x.family()) != Some(family) {
            return Err(Error::msg(format!(
                "{} isn't {what}.",
                crate::error::file_name(f)
            )));
        }
    }
    Ok(())
}

/// Runs a picture edit on each file, writing "name suffix.ext".
async fn each_picture(
    files: &[PathBuf],
    suffix: &'static str,
    wants_alpha: bool,
    ctx: &Ctx,
    edit: impl Fn(&image::DynamicImage) -> Result<image::DynamicImage> + Send + Sync + Clone + 'static,
) -> Result<Outcome> {
    need(files, Family::Picture, "a picture")?;
    let mut out = Vec::new();
    for (i, f) in files.iter().enumerate() {
        ctx.check()?;
        let target = picture::edit_target(f, wants_alpha);
        let path = ctx.output(f, suffix, target.ext());
        let (f2, p2, settings, edit) =
            (f.clone(), path.clone(), ctx.settings.clone(), edit.clone());
        blocking(move || picture::save(&edit(&picture::load(&f2)?)?, &p2, target, &settings))
            .await
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&path);
            })?;
        out.push(path);
        ctx.progress((i + 1) as f64 / files.len() as f64);
    }
    Ok(out.into())
}

/// Runs an async per-file job with progress split evenly and partial output removed on failure.
macro_rules! each_media {
    ($files:expr, $ctx:expr, $suffix:expr, $ext:expr, |$f:ident, $out:ident, $c:ident| $body:expr) => {{
        let files: &[PathBuf] = $files;
        let mut outputs = Vec::new();
        for (i, $f) in files.iter().enumerate() {
            let $out = $ctx.output($f, $suffix, $ext($f));
            let $c = $ctx.scaled(i as f64 / files.len() as f64, 1.0 / files.len() as f64);
            let $out = &$out;
            let result: Result<()> = $body.await;
            if let Err(e) = result {
                let _ = std::fs::remove_file($out);
                return Err(e);
            }
            outputs.push($out.clone());
        }
        Ok(Outcome::from(outputs))
    }};
}

fn same_ext(f: &Path) -> &'static str {
    Format::detect(f).map(|x| x.ext()).unwrap_or("mp4")
}

pub async fn run(request: ToolRequest, ctx: &Ctx) -> Result<Outcome> {
    use ToolRequest as T;
    match request {
        T::Compress { files, max_height } => {
            if files.is_empty() {
                return Err(Error::msg("Add files to compress."));
            }
            let mut outputs = Vec::new();
            let n = files.len() as f64;
            for (i, f) in files.iter().enumerate() {
                let c = ctx.scaled(i as f64 / n, 1.0 / n);
                outputs.push(compress_one(f, max_height, &c).await?);
            }
            Ok(outputs.into())
        }
        T::Metadata { files, tags, strip } => {
            let mut outputs = Vec::new();
            for f in &files {
                ctx.check()?;
                let format = Format::detect(f).ok_or_else(|| {
                    Error::msg(format!(
                        "{} isn't a format Forma knows.",
                        crate::error::file_name(f)
                    ))
                })?;
                let out = ctx.output(f, "clean", format.ext());
                let result = match format.family() {
                    Family::Sound | Family::Movie => {
                        crate::media::rewrite_tags(f, &tags, strip, &out, ctx).await
                    }
                    Family::Picture => {
                        let (a, b, s) = (f.clone(), out.clone(), ctx.settings.clone());
                        blocking(move || picture::strip_metadata(&a, &b, &s)).await
                    }
                    _ if format == Format::Pdf => {
                        let (a, b) = (f.clone(), out.clone());
                        blocking(move || crate::pdf::strip_metadata(&a, &b)).await
                    }
                    _ => Err(Error::msg(format!(
                        "{} files carry no metadata Forma can remove.",
                        format.label()
                    ))),
                };
                if let Err(e) = result {
                    let _ = std::fs::remove_file(&out);
                    return Err(e);
                }
                outputs.push(out);
            }
            Ok(outputs.into())
        }
        T::Tune { files, settings } => {
            each_picture(&files, "adjusted", false, ctx, move |img| {
                Ok(picture::tune(img, &settings))
            })
            .await
        }
        T::Backdrop { files, settings } => {
            let alpha = settings.radius > 0.0 || settings.color.eq_ignore_ascii_case("transparent");
            each_picture(&files, "backdrop", alpha, ctx, move |img| {
                Ok(picture::backdrop(img, &settings))
            })
            .await
        }
        T::CropPicture { file, region } => {
            each_picture(&[file], "cropped", false, ctx, move |img| {
                Ok(picture::crop(img, region))
            })
            .await
        }
        T::RedactPicture {
            file,
            regions,
            style,
        } => {
            if regions.is_empty() {
                return Err(Error::msg("Draw at least one area to hide."));
            }
            each_picture(&[file], "redacted", false, ctx, move |img| {
                Ok(picture::redact(img, &regions, style))
            })
            .await
        }
        T::Resize { files, settings } => {
            each_picture(&files, "resized", false, ctx, move |img| {
                picture::resize(img, &settings)
            })
            .await
        }
        T::Rotate { files, turn } => {
            each_picture(&files, "rotated", false, ctx, move |img| {
                Ok(picture::rotate(img, turn))
            })
            .await
        }
        T::ImagesToPdf {
            files,
            page_size,
            margin,
        } => {
            need(&files, Family::Picture, "a picture")?;
            let out = ctx.output(
                &files[0],
                if files.len() > 1 { "and more" } else { "" },
                "pdf",
            );
            let (o, c) = (out.clone(), ctx.clone());
            blocking(move || {
                crate::pdf::images_to_pdf(&files, page_size, margin.clamp(0.0, 144.0), &o, &c)
            })
            .await
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&out);
            })?;
            Ok(vec![out].into())
        }
        T::Collage {
            files,
            settings,
            format,
        } => {
            need(&files, Family::Picture, "a picture")?;
            if files.len() < 2 {
                return Err(Error::msg("Choose at least two pictures."));
            }
            let format = if matches!(format, Format::Jpg | Format::Png | Format::Webp) {
                format
            } else {
                Format::Png
            };
            let out = ctx.output(&files[0], "collage", format.ext());
            let (o, c) = (out.clone(), ctx.clone());
            blocking(move || {
                let mut images = Vec::new();
                for (i, f) in files.iter().enumerate() {
                    c.check()?;
                    images.push(picture::load(f)?);
                    c.progress((i + 1) as f64 / files.len() as f64 * 0.8);
                }
                picture::save(
                    &picture::collage(&images, &settings),
                    &o,
                    format,
                    &c.settings,
                )
            })
            .await
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&out);
            })?;
            Ok(vec![out].into())
        }
        T::TrimVideo {
            file,
            start,
            end,
            fade_in,
            fade_out,
        }
        | T::TrimAudio {
            file,
            start,
            end,
            fade_in,
            fade_out,
        } => {
            each_media!(&[file], ctx, "trimmed", same_ext, |f, out, c| {
                crate::media::trim(f, start, end, fade_in, fade_out, out, &c)
            })
        }
        T::CropVideo { file, region } => {
            each_media!(&[file], ctx, "cropped", same_ext, |f, out, c| {
                crate::media::crop(f, region, out, &c)
            })
        }
        T::Speed {
            file,
            factor,
            keep_audio,
        } => {
            let suffix = format!("{factor}×");
            each_media!(&[file], ctx, &suffix, same_ext, |f, out, c| {
                crate::media::speed(f, factor, keep_audio, out, &c)
            })
        }
        T::Join { files } => {
            if files.len() < 2 {
                return Err(Error::msg("Choose at least two videos."));
            }
            let out = ctx.output(&files[0], "joined", same_ext(&files[0]));
            crate::media::join(&files, &out, ctx)
                .await
                .inspect_err(|_| {
                    let _ = std::fs::remove_file(&out);
                })?;
            Ok(vec![out].into())
        }
        T::Frames {
            file,
            every,
            format,
        } => {
            let format = if matches!(format, Format::Jpg | Format::Png) {
                format
            } else {
                Format::Png
            };
            let folder = ctx.output_folder(&file, "frames")?;
            let frames = crate::media::frames(&file, every, format, &folder, ctx).await;
            if frames.is_err() {
                let _ = std::fs::remove_dir_all(&folder);
            }
            frames?;
            Ok(vec![folder].into())
        }
        T::SplitVideo { file, cuts, parts } => {
            Ok(crate::media::split(&file, &cuts, parts, ctx).await?.into())
        }
        T::RedactVideo {
            file,
            regions,
            style,
            window,
        } => {
            each_media!(&[file], ctx, "redacted", same_ext, |f, out, c| {
                crate::media::redact(f, &regions, style, window, out, &c)
            })
        }
        T::Normalize { files, loudness } => {
            each_media!(&files, ctx, "normalised", same_ext, |f, out, c| {
                crate::media::normalize(f, loudness, out, &c)
            })
        }
        T::Visualize {
            file,
            style,
            color,
            width,
            height,
        } => {
            each_media!(&[file], ctx, "visualised", |_: &Path| "mp4", |f, out, c| {
                crate::media::visualize(f, style, &color, width, height, out, &c)
            })
        }
        T::Channels { files, mode } => {
            each_media!(&files, ctx, "channels", same_ext, |f, out, c| {
                crate::media::channels(f, mode, out, &c)
            })
        }
        T::Bleep { file, ranges, tone } => {
            each_media!(&[file], ctx, "bleeped", same_ext, |f, out, c| {
                crate::media::bleep(f, &ranges, tone, out, &c)
            })
        }
        T::MarkupPdf { file, marks } => {
            need(std::slice::from_ref(&file), Family::Page, "a PDF")?;
            let out = ctx.output(&file, "marked up", "pdf");
            let o = out.clone();
            blocking(move || crate::pdf::markup(&file, &marks, &o))
                .await
                .inspect_err(|_| {
                    let _ = std::fs::remove_file(&out);
                })?;
            Ok(vec![out].into())
        }
        T::MergePdf { files } => {
            if files.len() < 2 {
                return Err(Error::msg("Choose at least two PDFs."));
            }
            let out = ctx.output(&files[0], "merged", "pdf");
            let o = out.clone();
            blocking(move || crate::pdf::merge(&files, &o))
                .await
                .inspect_err(|_| {
                    let _ = std::fs::remove_file(&out);
                })?;
            Ok(vec![out].into())
        }
        T::PagesPdf { files, picks } => {
            let out = ctx.output(&files[0], "arranged", "pdf");
            let o = out.clone();
            blocking(move || crate::pdf::assemble(&files, &picks, &o))
                .await
                .inspect_err(|_| {
                    let _ = std::fs::remove_file(&out);
                })?;
            Ok(vec![out].into())
        }
        T::SplitPdf { file, ranges } => {
            let c = ctx.clone();
            Ok(blocking(move || crate::pdf::split(&file, &ranges, &c))
                .await?
                .into())
        }
        T::Duplicate { files } => {
            let mut outputs = Vec::new();
            for f in files {
                outputs.push(blocking(move || files::duplicate(&f)).await?);
            }
            Ok(outputs.into())
        }
        T::Checksum { files } => {
            let c = ctx.clone();
            let text = blocking(move || files::checksum_report(&files, &c)).await?;
            Ok(Outcome {
                outputs: Vec::new(),
                text: Some(text),
            })
        }
        T::Zip { files } => {
            if files.is_empty() {
                return Err(Error::msg("Add files to zip."));
            }
            let name = if files.len() == 1 {
                files::stem(&files[0])
            } else {
                "Archive".into()
            };
            let folder = ctx.settings.folder_for(&files[0]);
            let out = files::claim(&folder, &name, "", "zip");
            let (o, c) = (out.clone(), ctx.clone());
            blocking(move || files::zip_files(&files, &o, &c))
                .await
                .inspect_err(|_| {
                    let _ = std::fs::remove_file(&out);
                })?;
            Ok(vec![out].into())
        }
    }
}

async fn compress_one(f: &Path, max_height: Option<u32>, ctx: &Ctx) -> Result<PathBuf> {
    let format = Format::detect(f);
    let family = format.map(|x| x.family());
    let squeeze = ctx.settings.squeeze;
    let (out, result) = match (format, family) {
        (Some(Format::Pdf), _) => {
            let out = ctx.output(f, "compressed", "pdf");
            let (a, b, c) = (f.to_path_buf(), out.clone(), ctx.clone());
            (
                out,
                blocking(move || crate::pdf::compress(&a, &b, &c)).await,
            )
        }
        (Some(fmt), Some(Family::Picture))
            if fmt != Format::Svg && fmt != Format::Gif && fmt != Format::Ico =>
        {
            // Lossy formats keep their format; PNG/TIFF/BMP become JPEG (or WebP with transparency).
            let img = {
                let a = f.to_path_buf();
                blocking(move || picture::load(&a)).await?
            };
            let target = match fmt {
                Format::Jpg | Format::Webp | Format::Avif | Format::Heic => fmt,
                _ if img.color().has_alpha() => Format::Webp,
                _ => Format::Jpg,
            };
            let out = ctx.output(f, "compressed", target.ext());
            let mut settings = (*ctx.settings).clone();
            settings.quality = squeeze.picture_quality();
            let max_side = match squeeze {
                crate::context::Squeeze::Light => 4096,
                crate::context::Squeeze::Medium => 2560,
                crate::context::Squeeze::Strong => 1600,
            };
            let o = out.clone();
            (
                out,
                blocking(move || {
                    let img = if img.width().max(img.height()) > max_side {
                        img.resize(max_side, max_side, image::imageops::FilterType::Lanczos3)
                    } else {
                        img
                    };
                    picture::save(&img, &o, target, &settings)
                })
                .await,
            )
        }
        (Some(fmt), Some(Family::Sound | Family::Movie)) => {
            let ext = if fmt.family() == Family::Movie
                && !matches!(fmt, Format::Mp4 | Format::Mov | Format::Mkv | Format::Webm)
            {
                "mp4"
            } else if fmt.family() == Family::Sound
                && matches!(fmt, Format::Wav | Format::Aiff | Format::Flac)
            {
                "m4a"
            } else {
                fmt.ext()
            };
            let out = ctx.output(f, "compressed", ext);
            let r = crate::media::compress(f, squeeze, max_height, &out, ctx).await;
            (out, r)
        }
        _ => {
            // Anything else goes into a ZIP.
            let out = files::claim(
                &ctx.settings.folder_for(f),
                &files::stem(f),
                "compressed",
                "zip",
            );
            let (a, b, c) = (f.to_path_buf(), out.clone(), ctx.clone());
            (
                out,
                blocking(move || files::zip_files(&[a], &b, &c).map(|_| ())).await,
            )
        }
    };
    match result {
        Ok(()) => Ok(out),
        Err(e) => {
            let _ = std::fs::remove_file(&out);
            Err(e)
        }
    }
}

// MARK: File details for the UI

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub format: Option<Format>,
    pub family: Option<Family>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<f64>,
    pub pages: Option<usize>,
    pub details: Vec<(String, String)>,
}

pub async fn inspect(path: &Path, ctx: &Ctx) -> FileInfo {
    let format = Format::detect(path);
    let mut info = FileInfo {
        path: path.to_path_buf(),
        name: crate::error::file_name(path),
        size: files::size(path),
        format,
        family: format.map(|f| f.family()),
        width: None,
        height: None,
        duration: None,
        pages: None,
        details: Vec::new(),
    };
    match info.family {
        Some(Family::Picture) => {
            if let Ok((w, h)) = image::image_dimensions(path) {
                info.width = Some(w);
                info.height = Some(h);
            }
        }
        Some(Family::Sound | Family::Movie) => {
            if let Ok(p) = crate::media::probe(path, ctx).await {
                info.duration = Some(p.duration);
                if p.has_video {
                    info.width = Some(p.width);
                    info.height = Some(p.height);
                }
                info.details = p.summary;
                info.details.extend(p.tags.into_iter().take(12));
            }
        }
        Some(Family::Page) if format == Some(Format::Pdf) => {
            let p = path.to_path_buf();
            info.pages = blocking(move || crate::pdf::page_count(&p)).await.ok();
        }
        _ => {}
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_parse_from_json() {
        let r: ToolRequest = serde_json::from_str(
            r#"{"tool":"resize","files":["/a.png"],"settings":{"width":100}}"#,
        )
        .unwrap();
        assert_eq!(r.id(), "resize");
        let r: ToolRequest = serde_json::from_str(
            r#"{"tool":"trimVideo","file":"/a.mp4","start":1,"end":2,"fadeIn":0.5}"#,
        )
        .unwrap();
        assert!(matches!(r, ToolRequest::TrimVideo { fade_in, .. } if fade_in == 0.5));
        let r: ToolRequest = serde_json::from_str(r##"{"tool":"markupPdf","file":"/a.pdf","marks":[{"kind":"text","page":0,"x":0.1,"y":0.1,"size":0.02,"text":"hi","color":"#000000"}]}"##).unwrap();
        assert_eq!(r.title(), "Mark up");
    }
}
