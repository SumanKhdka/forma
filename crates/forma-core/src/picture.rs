//! Pictures: reading every supported format, writing each target, and the edit tools.

use crate::context::Settings;
use crate::error::{Error, Result};
use crate::{Ctx, Format};
use image::{DynamicImage, GenericImageView, ImageReader, Rgb, RgbImage, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::Path;
#[cfg(not(windows))]
use std::path::PathBuf;
#[cfg(not(windows))]
use std::process::Command;
use std::sync::OnceLock;

// MARK: Reading

pub fn load(path: &Path) -> Result<DynamicImage> {
    match Format::detect(path) {
        Some(Format::Svg) => return load_svg(path, 2048),
        Some(Format::Heic) | Some(Format::Avif) => {
            if let Ok(img) = decode(path) {
                return Ok(img);
            }
            return via_system(path);
        }
        _ => {}
    }
    decode(path).or_else(|e| {
        if cfg!(any(target_os = "macos", windows)) {
            via_system(path).map_err(|_| e)
        } else {
            Err(e)
        }
    })
}

/// Whether this machine can read `format`. HEIC and AVIF rely on the system's codecs: built in on
/// macOS, and the HEIF / AV1 extensions from the Microsoft Store on Windows.
pub fn can_read(format: Format) -> bool {
    match format {
        Format::Heic | Format::Avif => system_codecs(),
        _ => true,
    }
}

/// Whether this machine can write `format` (HEIC needs the system's encoder).
pub fn can_write(format: Format) -> bool {
    match format {
        Format::Heic => system_codecs(),
        _ => true,
    }
}

fn system_codecs() -> bool {
    #[cfg(windows)]
    return crate::wincodec::heif_available();
    #[cfg(not(windows))]
    return sips().is_some();
}

/// Reads a picture with the operating system's own codecs.
fn via_system(path: &Path) -> Result<DynamicImage> {
    #[cfg(windows)]
    return crate::wincodec::read(path);
    #[cfg(not(windows))]
    return via_sips(path);
}

fn decode(path: &Path) -> Result<DynamicImage> {
    use image::ImageDecoder;
    let reader = ImageReader::open(path)
        .map_err(|_| Error::unreadable(path))?
        .with_guessed_format()?;
    let mut decoder = reader.into_decoder().map_err(|e| {
        Error::msg(format!(
            "Couldn't read {}: {e}",
            crate::error::file_name(path)
        ))
    })?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);
    Ok(img)
}

/// Rasterises an SVG so its longer side is `longest` pixels (never smaller than its own size).
pub fn load_svg(path: &Path, longest: u32) -> Result<DynamicImage> {
    use resvg::{tiny_skia, usvg};
    let data = std::fs::read(path).map_err(|_| Error::unreadable(path))?;
    let mut options = usvg::Options {
        resources_dir: path.parent().map(Path::to_path_buf),
        ..Default::default()
    };
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_data(&data, &options)
        .map_err(|e| Error::msg(format!("Couldn't read the SVG: {e}")))?;
    let size = tree.size();
    let scale = (longest as f32 / size.width().max(size.height())).max(1.0);
    let (w, h) = (
        (size.width() * scale).ceil() as u32,
        (size.height() * scale).ceil() as u32,
    );
    let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1))
        .ok_or_else(|| Error::msg("The SVG is too large."))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // tiny-skia stores premultiplied alpha.
    let mut rgba = RgbaImage::from_raw(pixmap.width(), pixmap.height(), pixmap.take())
        .ok_or_else(|| Error::msg("SVG render failed."))?;
    for p in rgba.pixels_mut() {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for c in 0..3 {
                p[c] = ((p[c] as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Ok(DynamicImage::ImageRgba8(rgba))
}

#[cfg(not(windows))]
fn sips() -> Option<PathBuf> {
    let p = PathBuf::from("/usr/bin/sips");
    (cfg!(target_os = "macos") && p.is_file()).then_some(p)
}

/// macOS's built-in converter reads HEIC/AVIF and anything else ImageIO knows.
#[cfg(not(windows))]
fn via_sips(path: &Path) -> Result<DynamicImage> {
    let sips = sips().ok_or_else(|| {
        Error::msg(format!(
            "{} needs macOS to read.",
            crate::error::file_name(path)
        ))
    })?;
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("frame.png");
    let status = Command::new(sips)
        .args(["-s", "format", "png"])
        .arg(path)
        .arg("--out")
        .arg(&out)
        .output()?;
    if !status.status.success() || !out.is_file() {
        return Err(Error::msg(format!(
            "Couldn't read {}.",
            crate::error::file_name(path)
        )));
    }
    Ok(image::open(&out)?)
}

// MARK: Writing

pub fn flatten(img: &DynamicImage, bg: Rgb<u8>) -> RgbImage {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }
    let rgba = img.to_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let p = rgba.get_pixel(x, y);
        let a = p[3] as u32;
        Rgb([0, 1, 2].map(|c| ((p[c] as u32 * a + bg[c] as u32 * (255 - a) + 127) / 255) as u8))
    })
}

pub fn jpeg_bytes(img: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let encoder =
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
    match img {
        DynamicImage::ImageLuma8(g) => g.write_with_encoder(encoder)?,
        other => flatten(other, Rgb([255, 255, 255])).write_with_encoder(encoder)?,
    }
    Ok(out)
}

fn webp_bytes(img: &DynamicImage, quality: u8) -> Vec<u8> {
    let (w, h) = img.dimensions();
    if img.color().has_alpha() {
        let rgba = img.to_rgba8();
        webp::Encoder::from_rgba(rgba.as_raw(), w, h)
            .encode(quality as f32)
            .to_vec()
    } else {
        let rgb = img.to_rgb8();
        webp::Encoder::from_rgb(rgb.as_raw(), w, h)
            .encode(quality as f32)
            .to_vec()
    }
}

/// Icons must be square and at most 256 px: centre the picture on a transparent square canvas.
fn icon_canvas(img: &DynamicImage) -> DynamicImage {
    let longest = img.width().max(img.height());
    let side = [16, 24, 32, 48, 64, 128, 256]
        .into_iter()
        .find(|s| *s >= longest)
        .unwrap_or(256);
    let fitted = if longest > side {
        img.resize(side, side, image::imageops::FilterType::Lanczos3)
    } else {
        img.clone()
    };
    let mut canvas = RgbaImage::new(side, side);
    image::imageops::overlay(
        &mut canvas,
        &fitted.to_rgba8(),
        ((side - fitted.width()) / 2) as i64,
        ((side - fitted.height()) / 2) as i64,
    );
    DynamicImage::ImageRgba8(canvas)
}

/// Saves `img` to `path` as `format` (a picture format, PDF, or TXT via text recognition).
pub fn save(img: &DynamicImage, path: &Path, format: Format, settings: &Settings) -> Result<()> {
    let q = settings.quality;
    match format {
        Format::Jpg => std::fs::write(path, jpeg_bytes(img, q)?)?,
        Format::Png => img.save_with_format(path, image::ImageFormat::Png)?,
        Format::Webp => std::fs::write(path, webp_bytes(img, q))?,
        Format::Avif => {
            let mut out = Vec::new();
            let enc = image::codecs::avif::AvifEncoder::new_with_speed_quality(&mut out, 6, q);
            if img.color().has_alpha() {
                img.to_rgba8().write_with_encoder(enc)?
            } else {
                img.to_rgb8().write_with_encoder(enc)?
            }
            std::fs::write(path, out)?;
        }
        Format::Tiff => img.save_with_format(path, image::ImageFormat::Tiff)?,
        Format::Bmp => DynamicImage::ImageRgb8(flatten(img, Rgb([255, 255, 255])))
            .save_with_format(path, image::ImageFormat::Bmp)?,
        Format::Gif => DynamicImage::ImageRgba8(img.to_rgba8())
            .save_with_format(path, image::ImageFormat::Gif)?,
        Format::Ico => icon_canvas(img).save_with_format(path, image::ImageFormat::Ico)?,
        #[cfg(windows)]
        Format::Heic => crate::wincodec::write_heic(img, path, q)?,
        #[cfg(not(windows))]
        Format::Heic => {
            let sips = sips().ok_or_else(|| Error::msg("Saving HEIC needs macOS or Windows."))?;
            let dir = tempfile::tempdir()?;
            let png = dir.path().join("frame.png");
            img.save_with_format(&png, image::ImageFormat::Png)?;
            let out = Command::new(sips)
                .args([
                    "-s",
                    "format",
                    "heic",
                    "-s",
                    "formatOptions",
                    &q.to_string(),
                ])
                .arg(&png)
                .arg("--out")
                .arg(path)
                .output()?;
            if !out.status.success() || !path.is_file() {
                return Err(Error::msg("macOS couldn't write the HEIC file."));
            }
        }
        _ => {
            return Err(Error::msg(format!(
                "Can't save a picture as {}.",
                format.label()
            )));
        }
    }
    Ok(())
}

/// The format an edit writes: the source's own when it can be written, otherwise PNG.
pub fn edit_target(source: &Path, wants_alpha: bool) -> Format {
    match Format::detect(source) {
        Some(Format::Svg) | Some(Format::Ico) | None => Format::Png,
        Some(Format::Heic) if !can_write(Format::Heic) => Format::Png,
        Some(f) if wants_alpha && !f.keeps_alpha() => Format::Png,
        Some(f) if f.family() == crate::Family::Picture => f,
        _ => Format::Png,
    }
}

// MARK: Text recognition

type OcrHook = dyn Fn(&Path) -> Result<String> + Send + Sync;
static OCR: OnceLock<Box<OcrHook>> = OnceLock::new();

/// The desktop shell installs the platform's recogniser (Apple Vision on macOS). Windows uses its
/// built-in recogniser here; elsewhere Tesseract.
pub fn set_ocr_hook(hook: impl Fn(&Path) -> Result<String> + Send + Sync + 'static) {
    let _ = OCR.set(Box::new(hook));
}

/// Whether pictures can be turned into text on this machine.
pub fn can_recognize_text() -> bool {
    #[cfg(windows)]
    if crate::wincodec::ocr_available() {
        return true;
    }
    OCR.get().is_some() || crate::external::find("tesseract", None).is_some()
}

pub fn recognize_text(path: &Path) -> Result<String> {
    if let Some(hook) = OCR.get() {
        return hook(path);
    }
    #[cfg(windows)]
    if crate::wincodec::ocr_available() {
        return crate::wincodec::recognize_text(path);
    }
    let tesseract = crate::external::find("tesseract", None).ok_or_else(|| {
        Error::msg(if cfg!(windows) {
            "Reading text from pictures needs a Windows OCR language (Settings → Time & language → Language) or Tesseract."
        } else {
            "Reading text from pictures needs Tesseract (brew install tesseract)."
        })
    })?;
    // Tesseract reads common formats only; hand it a PNG.
    let dir = tempfile::tempdir()?;
    let png = dir.path().join("page.png");
    load(path)?.save_with_format(&png, image::ImageFormat::Png)?;
    let out = crate::external::std_command(tesseract)
        .arg(&png)
        .arg("stdout")
        .output()?;
    if !out.status.success() {
        return Err(Error::msg("Tesseract couldn't read the picture."));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

// MARK: Lossless metadata removal

/// Removes EXIF/XMP/IPTC/comments from JPEG and text/EXIF chunks from PNG without re-encoding.
/// Other formats are re-encoded (their codecs here write no metadata).
pub fn strip_metadata(path: &Path, output: &Path, settings: &Settings) -> Result<()> {
    let data = std::fs::read(path).map_err(|_| Error::unreadable(path))?;
    match Format::detect(path) {
        Some(Format::Jpg) if data.starts_with(&[0xFF, 0xD8]) => {
            // A rotated photo depends on its EXIF orientation: bake it in before dropping EXIF.
            let img = decode(path)?;
            let raw = image::load_from_memory(&data)?;
            if img.dimensions() != raw.dimensions() || img.as_bytes() != raw.as_bytes() {
                return Ok(std::fs::write(output, jpeg_bytes(&img, 95)?)?);
            }
            std::fs::write(
                output,
                strip_jpeg(&data).ok_or_else(|| Error::msg("The JPEG file is damaged."))?,
            )?;
        }
        Some(Format::Png) if data.starts_with(b"\x89PNG") => {
            std::fs::write(
                output,
                strip_png(&data).ok_or_else(|| Error::msg("The PNG file is damaged."))?,
            )?;
        }
        Some(f) if f.family() == crate::Family::Picture && f != Format::Svg => {
            save(&load(path)?, output, f, settings)?
        }
        _ => return Err(Error::msg("Unsupported picture.")),
    }
    Ok(())
}

fn strip_jpeg(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![0xFF, 0xD8];
    let mut i = 2;
    while i + 4 <= data.len() {
        if data[i] != 0xFF {
            return None;
        }
        let marker = data[i + 1];
        if marker == 0xDA {
            out.extend_from_slice(&data[i..]); // start of scan: copy the rest verbatim
            return Some(out);
        }
        let len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        let end = (i + 2 + len).min(data.len());
        // APP1 (EXIF/XMP), APP12, APP13 (IPTC), COM are dropped; APP0, APP2 (ICC), APP14 kept.
        if !matches!(marker, 0xE1 | 0xEC | 0xED | 0xFE) {
            out.extend_from_slice(&data[i..end]);
        }
        i = end;
    }
    None
}

fn strip_png(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = data[..8].to_vec();
    let mut i = 8;
    while i + 12 <= data.len() {
        let len = u32::from_be_bytes(data[i..i + 4].try_into().ok()?) as usize;
        let kind = &data[i + 4..i + 8];
        let end = i + 12 + len;
        if end > data.len() {
            return None;
        }
        if !matches!(kind, b"tEXt" | b"zTXt" | b"iTXt" | b"eXIf" | b"tIME") {
            out.extend_from_slice(&data[i..end]);
        }
        i = end;
        if kind == b"IEND" {
            break;
        }
    }
    Some(out)
}

// MARK: Edits

/// A rectangle as fractions (0…1) of the picture, from the top-left.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Region {
    pub fn pixels(&self, width: u32, height: u32) -> (u32, u32, u32, u32) {
        let x = (self.x.clamp(0.0, 1.0) * width as f64).round() as u32;
        let y = (self.y.clamp(0.0, 1.0) * height as f64).round() as u32;
        let w = ((self.w.clamp(0.0, 1.0) * width as f64).round() as u32)
            .clamp(1, width.saturating_sub(x).max(1));
        let h = ((self.h.clamp(0.0, 1.0) * height as f64).round() as u32)
            .clamp(1, height.saturating_sub(y).max(1));
        (x.min(width - 1), y.min(height - 1), w, h)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Tune {
    /// Each −1…1; 0 leaves the picture unchanged.
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub warmth: f32,
    /// 0…1
    pub sharpen: f32,
    pub grayscale: bool,
}

pub fn tune(img: &DynamicImage, t: &Tune) -> DynamicImage {
    let mut rgba = img.to_rgba8();
    let contrast = 1.0 + t.contrast * if t.contrast > 0.0 { 1.5 } else { 0.9 };
    let saturation = if t.grayscale { 0.0 } else { 1.0 + t.saturation };
    for p in rgba.pixels_mut() {
        let mut c = [
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        ];
        for v in c.iter_mut() {
            *v += t.brightness * 0.5;
            *v = (*v - 0.5) * contrast + 0.5;
        }
        c[0] += t.warmth * 0.12;
        c[2] -= t.warmth * 0.12;
        let luma = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        for v in c.iter_mut() {
            *v = luma + (*v - luma) * saturation;
        }
        for i in 0..3 {
            p[i] = (c[i].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    let out = DynamicImage::ImageRgba8(rgba);
    let out = if t.sharpen > 0.0 {
        out.unsharpen(1.0 + t.sharpen * 1.5, 2)
    } else {
        out
    };
    if img.color().has_alpha() {
        out
    } else {
        DynamicImage::ImageRgb8(out.to_rgb8())
    }
}

pub fn parse_color(hex: &str) -> Rgba<u8> {
    let h = hex.trim().trim_start_matches('#');
    let v = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("ff"), 16).unwrap_or(255);
    match h.len() {
        8 => Rgba([v(0), v(2), v(4), v(6)]),
        6 => Rgba([v(0), v(2), v(4), 255]),
        _ => Rgba([255, 255, 255, 255]),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Backdrop {
    /// Space around the picture as a fraction of its longer side.
    pub padding: f32,
    /// "#rrggbb", "#rrggbbaa" or "transparent".
    pub color: String,
    /// Corner radius as a fraction of the shorter side (0…0.5).
    pub radius: f32,
    pub shadow: bool,
}

impl Default for Backdrop {
    fn default() -> Self {
        Backdrop {
            padding: 0.08,
            color: "#f2f2f7".into(),
            radius: 0.03,
            shadow: true,
        }
    }
}

fn rounded_mask(w: u32, h: u32, r: f32) -> image::GrayImage {
    image::GrayImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let cx = fx.clamp(r, w as f32 - r);
        let cy = fy.clamp(r, h as f32 - r);
        let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
        image::Luma([((r - d + 0.5).clamp(0.0, 1.0) * 255.0) as u8])
    })
}

pub fn backdrop(img: &DynamicImage, b: &Backdrop) -> DynamicImage {
    let (w, h) = img.dimensions();
    let pad = (b.padding.clamp(0.0, 1.0) * w.max(h) as f32).round() as u32;
    let radius = b.radius.clamp(0.0, 0.5) * w.min(h) as f32;
    let mut picture = img.to_rgba8();
    if radius >= 1.0 {
        let mask = rounded_mask(w, h, radius);
        for (p, m) in picture.pixels_mut().zip(mask.pixels()) {
            p[3] = (p[3] as u32 * m[0] as u32 / 255) as u8;
        }
    }
    let bg = if b.color.eq_ignore_ascii_case("transparent") {
        Rgba([0, 0, 0, 0])
    } else {
        parse_color(&b.color)
    };
    let mut canvas = RgbaImage::from_pixel(w + 2 * pad, h + 2 * pad, bg);
    if b.shadow && pad > 0 {
        let sigma = (w.max(h) as f32 * 0.02).max(2.0);
        let offset = (sigma * 0.6) as i64;
        let mut shadow = RgbaImage::new(canvas.width(), canvas.height());
        for (x, y, p) in picture.enumerate_pixels() {
            shadow.put_pixel(
                x + pad,
                (y as i64 + pad as i64 + offset).min(canvas.height() as i64 - 1) as u32,
                Rgba([0, 0, 0, (p[3] as f32 * 0.35) as u8]),
            );
        }
        // Blur a smaller copy: the result looks the same and is far quicker.
        let small = image::imageops::resize(
            &shadow,
            (shadow.width() / 4).max(1),
            (shadow.height() / 4).max(1),
            image::imageops::FilterType::Triangle,
        );
        let blurred = imageproc::filter::gaussian_blur_f32(&small, (sigma / 4.0).max(0.6));
        let shadow = image::imageops::resize(
            &blurred,
            canvas.width(),
            canvas.height(),
            image::imageops::FilterType::Triangle,
        );
        image::imageops::overlay(&mut canvas, &shadow, 0, 0);
    }
    image::imageops::overlay(&mut canvas, &picture, pad as i64, pad as i64);
    DynamicImage::ImageRgba8(canvas)
}

pub fn crop(img: &DynamicImage, region: Region) -> DynamicImage {
    let (x, y, w, h) = region.pixels(img.width(), img.height());
    img.crop_imm(x, y, w, h)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Redaction {
    #[default]
    Blur,
    Pixelate,
    Black,
}

pub fn redact(img: &DynamicImage, regions: &[Region], style: Redaction) -> DynamicImage {
    let mut out = img.to_rgba8();
    let (iw, ih) = out.dimensions();
    for r in regions {
        let (x, y, w, h) = r.pixels(iw, ih);
        let patch = image::imageops::crop_imm(&out, x, y, w, h).to_image();
        let replaced = match style {
            Redaction::Black => RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 255])),
            Redaction::Pixelate => {
                let block = (w.max(h) / 10).max(8);
                let small = image::imageops::resize(
                    &patch,
                    (w / block).max(1),
                    (h / block).max(1),
                    image::imageops::FilterType::Triangle,
                );
                image::imageops::resize(&small, w, h, image::imageops::FilterType::Nearest)
            }
            Redaction::Blur => {
                // Heavy blur on a reduced copy so no detail survives, then scale back.
                let small = image::imageops::resize(
                    &patch,
                    (w / 6).max(1),
                    (h / 6).max(1),
                    image::imageops::FilterType::Triangle,
                );
                let blurred =
                    imageproc::filter::gaussian_blur_f32(&small, (w.max(h) as f32 / 40.0).max(2.0));
                image::imageops::resize(&blurred, w, h, image::imageops::FilterType::Triangle)
            }
        };
        image::imageops::replace(&mut out, &replaced, x as i64, y as i64);
    }
    if img.color().has_alpha() {
        DynamicImage::ImageRgba8(out)
    } else {
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(out).to_rgb8())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Resize {
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Used when neither width nor height is given.
    pub percent: Option<f32>,
    /// With both width and height: stretch to exactly that size instead of fitting inside it.
    pub exact: bool,
}

pub fn resize(img: &DynamicImage, r: &Resize) -> Result<DynamicImage> {
    let (w, h) = img.dimensions();
    let (tw, th) = match (r.width.filter(|v| *v > 0), r.height.filter(|v| *v > 0)) {
        (Some(tw), Some(th)) if r.exact => (tw, th),
        (Some(tw), Some(th)) => {
            let s = (tw as f64 / w as f64).min(th as f64 / h as f64);
            ((w as f64 * s).round() as u32, (h as f64 * s).round() as u32)
        }
        (Some(tw), None) => (tw, (h as f64 * tw as f64 / w as f64).round() as u32),
        (None, Some(th)) => ((w as f64 * th as f64 / h as f64).round() as u32, th),
        (None, None) => {
            let p = r.percent.unwrap_or(50.0) as f64 / 100.0;
            ((w as f64 * p).round() as u32, (h as f64 * p).round() as u32)
        }
    };
    if tw == 0 || th == 0 || tw > 30_000 || th > 30_000 {
        return Err(Error::msg("Pick a size between 1 and 30,000 pixels."));
    }
    Ok(img.resize_exact(tw.max(1), th.max(1), image::imageops::FilterType::Lanczos3))
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Turn {
    /// Quarter turns clockwise (negative turns counter-clockwise).
    pub quarter_turns: i32,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
}

pub fn rotate(img: &DynamicImage, t: Turn) -> DynamicImage {
    let mut out = match t.quarter_turns.rem_euclid(4) {
        1 => img.rotate90(),
        2 => img.rotate180(),
        3 => img.rotate270(),
        _ => img.clone(),
    };
    if t.flip_horizontal {
        out = out.fliph();
    }
    if t.flip_vertical {
        out = out.flipv();
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Collage {
    pub columns: u32,
    /// Width of each cell in pixels; cells are square unless `aspect` says otherwise.
    pub cell: u32,
    /// Cell height ÷ width.
    pub aspect: f32,
    pub gap: u32,
    pub background: String,
    /// Fill each cell (cropping) rather than fitting the whole picture.
    pub fill: bool,
}

impl Default for Collage {
    fn default() -> Self {
        Collage {
            columns: 3,
            cell: 600,
            aspect: 1.0,
            gap: 16,
            background: "#ffffff".into(),
            fill: true,
        }
    }
}

pub fn collage(images: &[DynamicImage], c: &Collage) -> DynamicImage {
    let cols = c.columns.clamp(1, 12).min(images.len().max(1) as u32);
    let rows = (images.len() as u32).div_ceil(cols);
    let cw = c.cell.clamp(32, 4000);
    let ch = ((cw as f32 * c.aspect.clamp(0.2, 5.0)).round() as u32).max(1);
    let bg = if c.background.eq_ignore_ascii_case("transparent") {
        Rgba([0, 0, 0, 0])
    } else {
        parse_color(&c.background)
    };
    let mut canvas = RgbaImage::from_pixel(
        cols * cw + (cols + 1) * c.gap,
        rows * ch + (rows + 1) * c.gap,
        bg,
    );
    for (i, img) in images.iter().enumerate() {
        let (col, row) = (i as u32 % cols, i as u32 / cols);
        let tile = if c.fill {
            img.resize_to_fill(cw, ch, image::imageops::FilterType::Lanczos3)
        } else {
            img.resize(cw, ch, image::imageops::FilterType::Lanczos3)
        };
        let x = c.gap + col * (cw + c.gap) + (cw - tile.width()) / 2;
        let y = c.gap + row * (ch + c.gap) + (ch - tile.height()) / 2;
        image::imageops::overlay(&mut canvas, &tile.to_rgba8(), x as i64, y as i64);
    }
    DynamicImage::ImageRgba8(canvas)
}

/// Converts one picture to `target`.
pub fn convert(source: &Path, target: Format, output: &Path, ctx: &Ctx) -> Result<()> {
    match target {
        Format::Pdf => crate::pdf::images_to_pdf(
            &[source.to_path_buf()],
            crate::pdf::PageSize::Fit,
            0.0,
            output,
            ctx,
        ),
        Format::Txt => {
            let text = recognize_text(source)?;
            if text.trim().is_empty() {
                return Err(Error::msg(format!(
                    "No text was found in {}.",
                    crate::error::file_name(source)
                )));
            }
            Ok(std::fs::write(output, text + "\n")?)
        }
        _ => save(&load(source)?, output, target, &ctx.settings),
    }
}

pub fn encode_png(img: &DynamicImage) -> Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgba8(RgbaImage::from_fn(w, h, |x, y| {
            Rgba([(x * 255 / w) as u8, (y * 255 / h) as u8, 128, 255])
        }))
    }

    #[test]
    fn writes_every_writable_format() {
        let dir = tempfile::tempdir().unwrap();
        let img = gradient(120, 80);
        let settings = Settings::default();
        for f in [
            Format::Jpg,
            Format::Png,
            Format::Webp,
            Format::Avif,
            Format::Tiff,
            Format::Bmp,
            Format::Gif,
            Format::Ico,
        ] {
            let path = dir.path().join(format!("out.{}", f.ext()));
            save(&img, &path, f, &settings).unwrap();
            let back = load(&path).unwrap_or_else(|e| panic!("{f:?}: {e}"));
            if f == Format::Ico {
                assert_eq!(back.dimensions(), (128, 128));
            } else {
                assert_eq!(back.dimensions(), (120, 80), "{f:?}");
            }
        }
    }

    #[test]
    fn edits_have_expected_sizes() {
        let img = gradient(200, 100);
        assert_eq!(
            crop(
                &img,
                Region {
                    x: 0.25,
                    y: 0.5,
                    w: 0.5,
                    h: 0.5
                }
            )
            .dimensions(),
            (100, 50)
        );
        assert_eq!(
            resize(
                &img,
                &Resize {
                    width: Some(50),
                    ..Default::default()
                }
            )
            .unwrap()
            .dimensions(),
            (50, 25)
        );
        assert_eq!(
            resize(
                &img,
                &Resize {
                    width: Some(50),
                    height: Some(50),
                    ..Default::default()
                }
            )
            .unwrap()
            .dimensions(),
            (50, 25)
        );
        assert_eq!(
            rotate(
                &img,
                Turn {
                    quarter_turns: 1,
                    ..Default::default()
                }
            )
            .dimensions(),
            (100, 200)
        );
        assert_eq!(
            backdrop(&img, &Backdrop::default()).dimensions(),
            (232, 132)
        );
        assert_eq!(
            collage(
                &[img.clone(), img.clone(), img.clone(), img],
                &Collage {
                    columns: 2,
                    cell: 100,
                    gap: 10,
                    ..Default::default()
                }
            )
            .dimensions(),
            (230, 230)
        );
    }

    #[test]
    fn redaction_removes_detail() {
        let img = gradient(200, 100);
        let out = redact(
            &img,
            &[Region {
                x: 0.0,
                y: 0.0,
                w: 0.5,
                h: 1.0,
            }],
            Redaction::Black,
        )
        .to_rgb8();
        assert_eq!(out.get_pixel(10, 10), &Rgb([0, 0, 0]));
        assert_ne!(out.get_pixel(150, 10), &Rgb([0, 0, 0]));
    }

    #[test]
    fn tune_neutral_is_identity_and_grayscale_is_gray() {
        let img = gradient(20, 20);
        assert_eq!(tune(&img, &Tune::default()).to_rgba8(), img.to_rgba8());
        let p = *tune(
            &img,
            &Tune {
                grayscale: true,
                ..Default::default()
            },
        )
        .to_rgba8()
        .get_pixel(15, 3);
        assert!(p[0].abs_diff(p[1]) <= 1 && p[1].abs_diff(p[2]) <= 1);
    }

    #[test]
    fn strips_png_text_chunks() {
        let dir = tempfile::tempdir().unwrap();
        let png = encode_png(&gradient(4, 4)).unwrap();
        // Insert a tEXt chunk after IHDR.
        let mut tagged = png[..33].to_vec();
        let body = b"Author\0Someone";
        tagged.extend_from_slice(&(body.len() as u32).to_be_bytes());
        tagged.extend_from_slice(b"tEXt");
        tagged.extend_from_slice(body);
        tagged.extend_from_slice(&[0, 0, 0, 0]);
        tagged.extend_from_slice(&png[33..]);
        let src = dir.path().join("t.png");
        std::fs::write(&src, &tagged).unwrap();
        let out = dir.path().join("clean.png");
        strip_metadata(&src, &out, &Settings::default()).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), png);
    }

    #[test]
    fn svg_rasterises() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.svg");
        std::fs::write(&p, r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="red"/></svg>"#).unwrap();
        let img = load(&p).unwrap();
        assert_eq!(img.dimensions(), (2048, 1024));
        assert_eq!(img.to_rgba8().get_pixel(5, 5), &Rgba([255, 0, 0, 255]));
    }
}
