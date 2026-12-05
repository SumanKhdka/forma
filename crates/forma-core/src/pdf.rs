//! PDF work. lopdf edits and writes documents; PDFium (when its library is available) renders pages
//! and reads text more faithfully than lopdf can.

use crate::Ctx;
use crate::document::{Block, Doc, Span};
use crate::error::{Error, Result};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

// MARK: PDFium

static PDFIUM_DIR: OnceLock<PathBuf> = OnceLock::new();
static PDFIUM: OnceLock<std::result::Result<pdfium_render::prelude::Pdfium, String>> =
    OnceLock::new();

/// Where the app ships `libpdfium`. Call once at start-up, before any rendering.
pub fn set_pdfium_dir(dir: PathBuf) {
    let _ = PDFIUM_DIR.set(dir);
}

pub fn pdfium() -> Result<&'static pdfium_render::prelude::Pdfium> {
    use pdfium_render::prelude::Pdfium;
    PDFIUM
        .get_or_init(|| {
            let mut dirs: Vec<PathBuf> = PDFIUM_DIR.get().cloned().into_iter().collect();
            if let Some(d) = std::env::var_os("FORMA_PDFIUM_DIR") {
                dirs.push(d.into());
            }
            dirs.push(
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/pdfium"),
            );
            for dir in &dirs {
                let lib = Pdfium::pdfium_platform_library_name_at_path(dir);
                if lib.is_file() {
                    return Pdfium::bind_to_library(&lib)
                        .map(Pdfium::new)
                        .map_err(|e| e.to_string());
                }
            }
            Pdfium::bind_to_system_library()
                .map(Pdfium::new)
                .map_err(|_| "The PDF renderer (PDFium) isn't installed.".to_string())
        })
        .as_ref()
        .map_err(|e| Error::NeedsPdfium(e.clone()))
}

pub fn has_renderer() -> bool {
    pdfium().is_ok()
}

fn open_lopdf(path: &Path) -> Result<Document> {
    let doc = Document::load(path).map_err(|e| {
        Error::msg(format!(
            "Couldn't open {}: {e}",
            crate::error::file_name(path)
        ))
    })?;
    if doc.is_encrypted() {
        return Err(Error::msg(format!(
            "{} is password-protected.",
            crate::error::file_name(path)
        )));
    }
    Ok(doc)
}

pub fn page_count(path: &Path) -> Result<usize> {
    Ok(open_lopdf(path)?.get_pages().len())
}

/// Text of every page. Uses PDFium when present, otherwise lopdf's simpler extractor.
pub fn page_texts(path: &Path) -> Result<Vec<String>> {
    if let Ok(pdfium) = pdfium() {
        let doc = pdfium
            .load_pdf_from_file(path, None)
            .map_err(|e| Error::msg(format!("Couldn't open the PDF: {e}")))?;
        // `all()` clips to the rotated page size and misses text on rotated pages; use a huge rect.
        let everywhere =
            pdfium_render::prelude::PdfRect::new_from_values(-1.0e5, -1.0e5, 1.0e5, 1.0e5);
        return Ok(doc
            .pages()
            .iter()
            .map(|p| {
                p.text()
                    .map(|t| t.inside_rect(everywhere))
                    .unwrap_or_default()
            })
            .collect());
    }
    let doc = open_lopdf(path)?;
    Ok(doc
        .get_pages()
        .keys()
        .map(|n| {
            doc.extract_text(&[*n])
                .unwrap_or_default()
                .trim()
                .to_string()
        })
        .collect())
}

/// Renders one page to an image `width` pixels wide.
pub fn render_page(path: &Path, index: usize, width: u32) -> Result<image::DynamicImage> {
    use pdfium_render::prelude::PdfRenderConfig;
    let pdfium = pdfium()?;
    let doc = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| Error::msg(format!("Couldn't open the PDF: {e}")))?;
    let page = doc
        .pages()
        .get(index as _)
        .map_err(|e| Error::msg(e.to_string()))?;
    let bitmap = page
        .render_with_config(
            &PdfRenderConfig::new()
                .set_target_width(width as _)
                .set_maximum_height(width as i32 * 4),
        )
        .map_err(|e| Error::msg(e.to_string()))?;
    bitmap.as_image().map_err(|e| Error::msg(e.to_string()))
}

/// Writes each page as a picture into `folder`.
pub fn render_pages(
    path: &Path,
    folder: &Path,
    format: crate::Format,
    ctx: &Ctx,
) -> Result<Vec<PathBuf>> {
    use pdfium_render::prelude::PdfRenderConfig;
    let pdfium = pdfium()?;
    let doc = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| Error::msg(format!("Couldn't open the PDF: {e}")))?;
    let count = doc.pages().len() as usize;
    let base = crate::files::stem(path);
    let mut out = Vec::new();
    for (i, page) in doc.pages().iter().enumerate() {
        ctx.check()?;
        // 2× for 72-dpi points gives a sharp 144 dpi image.
        let width = (page.width().value * 2.0).round().max(16.0) as i32;
        let img = page
            .render_with_config(
                &PdfRenderConfig::new()
                    .set_target_width(width)
                    .set_maximum_height(width * 4),
            )
            .and_then(|b| b.as_image())
            .map_err(|e| Error::msg(e.to_string()))?;
        let target = crate::files::claim(folder, &base, &format!("page {}", i + 1), format.ext());
        crate::picture::save(&img, &target, format, &ctx.settings)?;
        out.push(target);
        ctx.progress((i + 1) as f64 / count as f64);
    }
    Ok(out)
}

// MARK: Assembling pages (merge, split, arrange)

/// A page taken from a source document, with extra clockwise rotation in degrees.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Pick {
    pub source: usize,
    /// 0-based page index within that source.
    pub page: usize,
    #[serde(default)]
    pub rotate: i32,
}

fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut current = page;
    for _ in 0..32 {
        let node = doc.get_dictionary(current).ok()?;
        if let Ok(v) = node.get(key) {
            return Some(v.clone());
        }
        current = node.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

/// Builds a new document from pages of `sources`, in the order given. Pages may repeat.
pub fn assemble(sources: &[PathBuf], picks: &[Pick], output: &Path) -> Result<()> {
    if picks.is_empty() {
        return Err(Error::msg("No pages were chosen."));
    }
    let mut out = Document::with_version("1.7");
    let pages_id = out.new_object_id();
    let mut kids = Vec::new();
    let mut loaded: Vec<Option<(Vec<ObjectId>, std::collections::BTreeMap<ObjectId, Object>)>> =
        vec![None; sources.len()];

    for pick in picks {
        let slot = loaded
            .get_mut(pick.source)
            .ok_or_else(|| Error::msg("A page refers to a missing file."))?;
        if slot.is_none() {
            let mut doc = open_lopdf(&sources[pick.source])?;
            // Resolve inherited attributes before pages leave their tree.
            for id in doc.get_pages().into_values() {
                let mut dict = doc.get_dictionary(id)?.clone();
                for key in [&b"MediaBox"[..], b"CropBox", b"Resources", b"Rotate"] {
                    if dict.get(key).is_err()
                        && let Some(v) = inherited(&doc, id, key)
                    {
                        dict.set(key, v);
                    }
                }
                if dict.get(b"MediaBox").is_err() {
                    dict.set("MediaBox", vec![0.into(), 0.into(), 612.into(), 792.into()]);
                }
                doc.objects.insert(id, Object::Dictionary(dict));
            }
            doc.renumber_objects_with(out.max_id + 1);
            let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
            out.max_id = doc.max_id;
            // Copy everything except the old tree nodes and catalog; pages are copied per pick.
            let mut skip: std::collections::HashSet<ObjectId> = pages.iter().copied().collect();
            for (id, obj) in &doc.objects {
                if let Ok(d) = obj.as_dict()
                    && matches!(
                        d.get(b"Type").and_then(Object::as_name),
                        Ok(b"Pages") | Ok(b"Catalog")
                    )
                {
                    skip.insert(*id);
                }
            }
            let page_dicts = pages
                .iter()
                .map(|id| (*id, doc.objects[id].clone()))
                .collect();
            for (id, obj) in doc.objects.into_iter() {
                if !skip.contains(&id) {
                    out.objects.insert(id, obj);
                }
            }
            *slot = Some((pages, page_dicts));
        }
        let (pages, dicts) = slot.as_ref().unwrap();
        let page_id = *pages
            .get(pick.page)
            .ok_or_else(|| Error::msg(format!("Page {} doesn't exist.", pick.page + 1)))?;
        let mut dict = dicts[&page_id].as_dict()?.clone();
        let current = dict.get(b"Rotate").and_then(Object::as_i64).unwrap_or(0) as i32;
        dict.set("Rotate", ((current + pick.rotate) % 360 + 360) % 360);
        dict.set("Parent", pages_id);
        kids.push(Object::Reference(out.add_object(dict)));
    }

    let count = kids.len() as i64;
    out.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }),
    );
    let catalog = out.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    out.trailer.set("Root", catalog);
    out.prune_objects();
    out.renumber_objects();
    out.compress();
    out.save(output)?;
    Ok(())
}

pub fn merge(files: &[PathBuf], output: &Path) -> Result<()> {
    let mut picks = Vec::new();
    for (i, f) in files.iter().enumerate() {
        for p in 0..page_count(f)? {
            picks.push(Pick {
                source: i,
                page: p,
                rotate: 0,
            });
        }
    }
    assemble(files, &picks, output)
}

/// Parses "1-3, 5, 8-" (1-based, inclusive) into 0-based page groups. `None` means one file per page.
pub fn parse_ranges(spec: &str, count: usize) -> Result<Vec<Vec<usize>>> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Ok((0..count).map(|p| vec![p]).collect());
    }
    let mut groups = Vec::new();
    for part in spec
        .split([',', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let bad = || {
            Error::msg(format!(
                "“{part}” isn't a page range. Use something like 1-3, 5, 8-."
            ))
        };
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (
                if a.trim().is_empty() {
                    1
                } else {
                    a.trim().parse().map_err(|_| bad())?
                },
                if b.trim().is_empty() {
                    count
                } else {
                    b.trim().parse().map_err(|_| bad())?
                },
            ),
            None => {
                let n: usize = part.parse().map_err(|_| bad())?;
                (n, n)
            }
        };
        if a == 0 || b < a || b > count {
            return Err(Error::msg(format!("Pages {part} are outside 1–{count}.")));
        }
        groups.push((a - 1..b).collect());
    }
    Ok(groups)
}

pub fn split(path: &Path, spec: &str, ctx: &Ctx) -> Result<Vec<PathBuf>> {
    let count = page_count(path)?;
    let groups = parse_ranges(spec, count)?;
    let folder = ctx.output_folder(path, "pages")?;
    let base = crate::files::stem(path);
    let mut out = Vec::new();
    for (i, group) in groups.iter().enumerate() {
        ctx.check()?;
        let label = if group.len() == 1 {
            format!("p{}", group[0] + 1)
        } else {
            format!("p{}-{}", group[0] + 1, group[group.len() - 1] + 1)
        };
        let target = crate::files::claim(&folder, &base, &label, "pdf");
        let picks: Vec<Pick> = group
            .iter()
            .map(|&p| Pick {
                source: 0,
                page: p,
                rotate: 0,
            })
            .collect();
        assemble(&[path.to_path_buf()], &picks, &target)?;
        out.push(target);
        ctx.progress((i + 1) as f64 / groups.len() as f64);
    }
    Ok(out)
}

// MARK: Housekeeping

pub fn strip_metadata(path: &Path, output: &Path) -> Result<()> {
    let mut doc = open_lopdf(path)?;
    doc.trailer.remove(b"Info");
    if let Ok(cat) = doc.catalog_mut() {
        cat.remove(b"Metadata");
    }
    doc.prune_objects();
    doc.save(output)?;
    Ok(())
}

/// Recompresses streams and big JPEG images. Keeps the original if the result isn't smaller.
pub fn compress(path: &Path, output: &Path, ctx: &Ctx) -> Result<()> {
    let mut doc = open_lopdf(path)?;
    let quality = ctx.settings.squeeze.picture_quality();
    let max_side = match ctx.settings.squeeze {
        crate::context::Squeeze::Light => 2400,
        crate::context::Squeeze::Medium => 1800,
        crate::context::Squeeze::Strong => 1300,
    };
    let ids: Vec<ObjectId> = doc.objects.keys().copied().collect();
    for (i, id) in ids.iter().enumerate() {
        ctx.check()?;
        ctx.progress(i as f64 / ids.len() as f64 * 0.9);
        let Some(Object::Stream(stream)) = doc.objects.get_mut(id) else {
            continue;
        };
        let is_jpeg_image = stream.dict.get(b"Subtype").and_then(Object::as_name).ok()
            == Some(b"Image")
            && stream.dict.get(b"Filter").and_then(Object::as_name).ok() == Some(b"DCTDecode")
            && matches!(
                stream.dict.get(b"ColorSpace").and_then(Object::as_name),
                Ok(b"DeviceRGB") | Ok(b"DeviceGray")
            );
        if !is_jpeg_image || stream.content.len() < 60_000 || stream.dict.get(b"SMask").is_ok() {
            continue;
        }
        let Ok(img) =
            image::load_from_memory_with_format(&stream.content, image::ImageFormat::Jpeg)
        else {
            continue;
        };
        let gray = stream
            .dict
            .get(b"ColorSpace")
            .and_then(Object::as_name)
            .ok()
            == Some(b"DeviceGray");
        let img = if img.width().max(img.height()) > max_side {
            img.resize(max_side, max_side, image::imageops::FilterType::Lanczos3)
        } else {
            img
        };
        let bytes = if gray {
            crate::picture::jpeg_bytes(&image::DynamicImage::ImageLuma8(img.to_luma8()), quality)?
        } else {
            crate::picture::jpeg_bytes(&img, quality)?
        };
        if bytes.len() < stream.content.len() {
            stream.dict.set("Width", img.width() as i64);
            stream.dict.set("Height", img.height() as i64);
            stream.dict.set("BitsPerComponent", 8);
            stream.dict.remove(b"DecodeParms");
            stream.dict.remove(b"Decode");
            stream.set_content(bytes);
        }
    }
    doc.prune_objects();
    doc.compress();
    let tmp = tempfile::NamedTempFile::new_in(output.parent().unwrap_or(Path::new(".")))?;
    doc.save(tmp.path())?;
    if crate::files::size(tmp.path()) < crate::files::size(path) {
        tmp.persist(output).map_err(|e| Error::Io(e.error))?;
    } else {
        std::fs::copy(path, output)?;
    }
    ctx.progress(1.0);
    Ok(())
}

// MARK: Markup

/// Annotations drawn into page content. Coordinates are fractions (0…1) of the page as displayed,
/// measured from the top-left, so the front end never needs to know PDF units.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Mark {
    Highlight {
        page: usize,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        color: String,
    },
    Box {
        page: usize,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        color: String,
        #[serde(default)]
        filled: bool,
    },
    Ink {
        page: usize,
        points: Vec<[f64; 2]>,
        color: String,
        width: f64,
    },
    Text {
        page: usize,
        x: f64,
        y: f64,
        size: f64,
        text: String,
        color: String,
    },
}

fn rgb(hex: &str) -> (f64, f64, f64) {
    let h = hex.trim_start_matches('#');
    let v = |i: usize| {
        u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f64 / 255.0
    };
    if h.len() >= 6 {
        (v(0), v(2), v(4))
    } else {
        (0.0, 0.0, 0.0)
    }
}

fn number(o: &Object) -> f64 {
    match o {
        Object::Integer(i) => *i as f64,
        Object::Real(r) => *r,
        _ => 0.0,
    }
}

pub fn markup(path: &Path, marks: &[Mark], output: &Path) -> Result<()> {
    let mut doc = open_lopdf(path)?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let mut per_page: std::collections::BTreeMap<usize, Vec<&Mark>> = Default::default();
    for m in marks {
        let p = match m {
            Mark::Highlight { page, .. }
            | Mark::Box { page, .. }
            | Mark::Ink { page, .. }
            | Mark::Text { page, .. } => *page,
        };
        per_page.entry(p).or_default().push(m);
    }
    let gs_id = doc.add_object(
        dictionary! { "Type" => "ExtGState", "ca" => 0.38, "CA" => 0.38, "BM" => "Multiply" },
    );
    let font_id = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" });

    for (index, marks) in per_page {
        let &page_id = pages
            .get(index)
            .ok_or_else(|| Error::msg(format!("Page {} doesn't exist.", index + 1)))?;
        let mb: Vec<f64> = inherited(&doc, page_id, b"CropBox")
            .or_else(|| inherited(&doc, page_id, b"MediaBox"))
            .and_then(|o| o.as_array().ok().map(|a| a.iter().map(number).collect()))
            .filter(|v: &Vec<f64>| v.len() == 4)
            .unwrap_or(vec![0.0, 0.0, 612.0, 792.0]);
        let (x0, y0, pw, ph) = (mb[0], mb[1], mb[2] - mb[0], mb[3] - mb[1]);
        let rot = ((inherited(&doc, page_id, b"Rotate")
            .map(|o| number(&o) as i32)
            .unwrap_or(0)
            % 360)
            + 360)
            % 360;
        // Displayed fraction → user space, undoing the page's /Rotate.
        let map = |u: f64, v: f64| -> (f64, f64) {
            let (a, b) = match rot {
                90 => (v, u),
                180 => (1.0 - u, v),
                270 => (1.0 - v, 1.0 - u),
                _ => (u, 1.0 - v),
            };
            (x0 + a * pw, y0 + b * ph)
        };
        let scale = if rot == 90 || rot == 270 { ph } else { pw };
        let mut ops = String::from("q\n");
        for m in marks {
            match m {
                Mark::Highlight {
                    x, y, w, h, color, ..
                }
                | Mark::Box {
                    x, y, w, h, color, ..
                } => {
                    let (ax, ay) = map(*x, *y);
                    let (bx, by) = map(x + w, y + h);
                    let (r, g, b) = rgb(color);
                    let rect = format!(
                        "{:.2} {:.2} {:.2} {:.2} re",
                        ax.min(bx),
                        ay.min(by),
                        (bx - ax).abs(),
                        (by - ay).abs()
                    );
                    match m {
                        Mark::Highlight { .. } => ops.push_str(&format!(
                            "q /FormaHL gs {r:.3} {g:.3} {b:.3} rg {rect} f Q\n"
                        )),
                        Mark::Box { filled: true, .. } => {
                            ops.push_str(&format!("q {r:.3} {g:.3} {b:.3} rg {rect} f Q\n"))
                        }
                        _ => ops.push_str(&format!("q {r:.3} {g:.3} {b:.3} RG 2 w {rect} S Q\n")),
                    }
                }
                Mark::Ink {
                    points,
                    color,
                    width,
                    ..
                } if points.len() > 1 => {
                    let (r, g, b) = rgb(color);
                    ops.push_str(&format!(
                        "q {r:.3} {g:.3} {b:.3} RG {:.2} w 1 J 1 j ",
                        width.max(0.2)
                    ));
                    for (i, p) in points.iter().enumerate() {
                        let (px, py) = map(p[0], p[1]);
                        ops.push_str(&format!(
                            "{px:.2} {py:.2} {} ",
                            if i == 0 { "m" } else { "l" }
                        ));
                    }
                    ops.push_str("S Q\n");
                }
                Mark::Text {
                    x,
                    y,
                    size,
                    text,
                    color,
                    ..
                } => {
                    let (r, g, b) = rgb(color);
                    let size = size * scale; // size is a fraction of the page width
                    let angle = match rot {
                        90 => 90.0f64,
                        180 => 180.0,
                        270 => 270.0,
                        _ => 0.0,
                    }
                    .to_radians();
                    for (i, line) in text.lines().enumerate() {
                        let (tx, ty) = map(
                            *x,
                            y + (i as f64 + 0.8) * size * 1.25
                                / if rot == 90 || rot == 270 { pw } else { ph },
                        );
                        let (c, s) = (angle.cos(), angle.sin());
                        ops.push_str(&format!("BT /FormaF {size:.2} Tf {r:.3} {g:.3} {b:.3} rg {c:.4} {s:.4} {:.4} {c:.4} {tx:.2} {ty:.2} Tm ({}) Tj ET\n", -s, pdf_string(line)));
                    }
                }
                _ => {}
            }
        }
        ops.push_str("Q\n");
        // Wrap the existing content so its graphics state can't leak into ours.
        let existing = doc.get_page_contents(page_id);
        if !existing.is_empty() {
            let open = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
            let close = doc.add_object(Stream::new(Dictionary::new(), b"\nQ\n".to_vec()));
            let mut list: Vec<Object> = vec![open.into()];
            list.extend(existing.into_iter().map(Object::Reference));
            list.push(close.into());
            doc.get_dictionary_mut(page_id)?.set("Contents", list);
        }
        doc.add_page_contents(page_id, ops.into_bytes())?;
        let resources = match inherited(&doc, page_id, b"Resources") {
            Some(Object::Reference(id)) => doc.get_dictionary(id)?.clone(),
            Some(Object::Dictionary(d)) => d,
            _ => Dictionary::new(),
        };
        let mut resources = resources;
        let add = |res: &mut Dictionary, doc: &Document, key: &[u8], name: &str, id: ObjectId| {
            let mut sub = match res.get(key) {
                Ok(Object::Reference(r)) => doc.get_dictionary(*r).cloned().unwrap_or_default(),
                Ok(Object::Dictionary(d)) => d.clone(),
                _ => Dictionary::new(),
            };
            sub.set(name, id);
            res.set(key, sub);
        };
        add(&mut resources, &doc, b"ExtGState", "FormaHL", gs_id);
        add(&mut resources, &doc, b"Font", "FormaF", font_id);
        doc.get_dictionary_mut(page_id)?.set("Resources", resources);
    }
    doc.compress();
    doc.save(output)?;
    Ok(())
}

// MARK: Writing PDFs

const A4: (f64, f64) = (595.28, 841.89);
const LETTER: (f64, f64) = (612.0, 792.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PageSize {
    /// Each page takes the size of its picture.
    #[default]
    Fit,
    A4,
    Letter,
}

fn pdf_string(text: &str) -> String {
    let mut out = String::new();
    for b in winansi(text) {
        match b {
            b'(' | b')' | b'\\' => {
                out.push('\\');
                out.push(b as char);
            }
            32..=126 => out.push(b as char),
            _ => out.push_str(&format!("\\{b:03o}")),
        }
    }
    out
}

/// Encodes to WinAnsi (cp1252); characters outside it become '?'.
fn winansi(text: &str) -> Vec<u8> {
    const HIGH: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8D}Ž\u{8F}\u{90}‘’“”•–—˜™š›œ\u{9D}žŸ";
    text.chars()
        .filter(|c| *c != '\n' && *c != '\r')
        .map(|c| match c as u32 {
            0x09 => b' ',
            0..=0x7F | 0xA0..=0xFF => c as u32 as u8,

            _ => HIGH
                .chars()
                .position(|h| h == c)
                .map(|i| 0x80 + i as u8)
                .unwrap_or(match c {
                    '−' => b'-',
                    '\u{2009}' | '\u{202F}' => b' ',
                    _ => b'?',
                }),
        })
        .collect()
}

const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const HELV_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

#[derive(Clone, Copy, PartialEq)]
enum Face {
    Regular,
    Bold,
    Italic,
    BoldItalic,
    Mono,
}

impl Face {
    fn of(span: &Span, force_bold: bool) -> Face {
        if span.code {
            return Face::Mono;
        }
        match (span.bold || force_bold, span.italic) {
            (true, true) => Face::BoldItalic,
            (true, false) => Face::Bold,
            (false, true) => Face::Italic,
            _ => Face::Regular,
        }
    }
    fn resource(self) -> &'static str {
        match self {
            Face::Regular => "F1",
            Face::Bold => "F2",
            Face::Italic => "F3",
            Face::BoldItalic => "F4",
            Face::Mono => "F5",
        }
    }
    fn width(self, text: &str, size: f64) -> f64 {
        let units: u32 = winansi(text)
            .iter()
            .map(|&b| match self {
                Face::Mono => 600,
                Face::Bold | Face::BoldItalic => {
                    if (32..127).contains(&b) {
                        HELV_BOLD[(b - 32) as usize] as u32
                    } else {
                        580
                    }
                }
                _ => {
                    if (32..127).contains(&b) {
                        HELV[(b - 32) as usize] as u32
                    } else {
                        556
                    }
                }
            })
            .sum();
        units as f64 * size / 1000.0
    }
}

struct Run {
    face: Face,
    text: String,
    color: (f64, f64, f64),
}

struct Writer {
    pages: Vec<String>,
    ops: String,
    y: f64,
    size: (f64, f64),
    margin: f64,
}

impl Writer {
    fn new(size: (f64, f64)) -> Self {
        Writer {
            pages: Vec::new(),
            ops: String::new(),
            y: size.1 - 64.0,
            size,
            margin: 64.0,
        }
    }
    fn new_page(&mut self) {
        self.pages.push(std::mem::take(&mut self.ops));
        self.y = self.size.1 - self.margin;
    }
    fn ensure(&mut self, height: f64) {
        if self.y - height < self.margin && self.y < self.size.1 - self.margin {
            self.new_page();
        }
    }
    fn width(&self) -> f64 {
        self.size.0 - 2.0 * self.margin
    }

    /// Lays out runs with word wrapping. Returns nothing; advances `y`.
    fn paragraph(
        &mut self,
        runs: &[Run],
        size: f64,
        indent: f64,
        leading: f64,
        marker: Option<&str>,
    ) {
        let max = self.width() - indent;
        // Break runs into words (keeping trailing spaces) while preserving explicit line breaks.
        let mut lines: Vec<Vec<(Face, String, (f64, f64, f64), f64)>> = vec![Vec::new()];
        let mut line_width = 0.0;
        for run in runs {
            for (pi, piece) in run.text.split('\n').enumerate() {
                if pi > 0 {
                    lines.push(Vec::new());
                    line_width = 0.0;
                }
                for word in piece.split_inclusive(' ') {
                    let mut word = word.to_string();
                    let mut w = run.face.width(&word, size);
                    if line_width + run.face.width(word.trim_end(), size) > max && line_width > 0.0
                    {
                        lines.push(Vec::new());
                        line_width = 0.0;
                    }
                    // Hard-split words longer than a whole line.
                    while w > max && word.chars().count() > 1 {
                        let mut cut = word.len();
                        while cut > 1 && run.face.width(&word[..cut], size) > max {
                            cut = word[..cut]
                                .char_indices()
                                .last()
                                .map(|(i, _)| i)
                                .unwrap_or(1)
                                .max(1);
                        }
                        let head = word[..cut].to_string();
                        lines.last_mut().unwrap().push((
                            run.face,
                            head.clone(),
                            run.color,
                            run.face.width(&head, size),
                        ));
                        lines.push(Vec::new());
                        word = word[cut..].to_string();
                        w = run.face.width(&word, size);
                    }
                    lines
                        .last_mut()
                        .unwrap()
                        .push((run.face, word, run.color, w));
                    line_width += w;
                }
            }
        }
        for (i, line) in lines.iter().enumerate() {
            self.ensure(size * leading);
            self.y -= size * leading;
            let x = self.margin + indent;
            if i == 0
                && let Some(m) = marker
            {
                self.ops.push_str(&format!(
                    "BT /F1 {size:.2} Tf 0.2 0.2 0.25 rg {:.2} {:.2} Td ({}) Tj ET\n",
                    x - 16.0,
                    self.y,
                    pdf_string(m)
                ));
            }
            // One text object per line; consecutive words in the same face share a Tj so text
            // extractors (and copy-paste) see whole phrases. Tj advances by the font's own widths.
            let mut segments: Vec<(Face, String, (f64, f64, f64))> = Vec::new();
            for (face, text, color, _) in line {
                match segments.last_mut() {
                    Some((f, t, c)) if f == face && c == color => t.push_str(text),
                    _ => segments.push((*face, text.clone(), *color)),
                }
            }
            if let Some(last) = segments.last_mut() {
                last.1 = last.1.trim_end().to_string();
            }
            if segments.iter().any(|(_, t, _)| !t.trim().is_empty()) {
                self.ops.push_str(&format!("BT {x:.2} {:.2} Td ", self.y));
                for (face, text, (r, g, b)) in &segments {
                    self.ops.push_str(&format!(
                        "/{} {size:.2} Tf {r:.3} {g:.3} {b:.3} rg ({}) Tj ",
                        face.resource(),
                        pdf_string(text)
                    ));
                }
                self.ops.push_str("ET\n");
            }
        }
    }

    fn finish(mut self) -> Vec<String> {
        if !self.ops.is_empty() || self.pages.is_empty() {
            self.new_page();
        }
        self.pages
    }
}

const INK: (f64, f64, f64) = (0.11, 0.11, 0.14);
const LINK: (f64, f64, f64) = (0.29, 0.27, 0.95);

fn runs(spans: &[Span], force_bold: bool, color: (f64, f64, f64)) -> Vec<Run> {
    spans
        .iter()
        .map(|s| Run {
            face: Face::of(s, force_bold),
            text: s.text.clone(),
            color: if s.link.is_some() { LINK } else { color },
        })
        .collect()
}

/// Lays out a document on A4 pages with the standard PDF fonts.
pub fn write_document(doc: &Doc, output: &Path) -> Result<()> {
    let mut w = Writer::new(A4);
    for (i, block) in doc.blocks.iter().enumerate() {
        match block {
            Block::Heading(level, spans) => {
                let size = [22.0, 17.0, 14.0, 12.5, 11.5, 11.0][(*level as usize - 1).min(5)];
                if i > 0 {
                    w.y -= size * 0.7;
                }
                w.ensure(size * 3.0);
                w.paragraph(&runs(spans, true, INK), size, 0.0, 1.3, None);
                w.y -= size * 0.35;
            }
            Block::Paragraph(spans) => {
                w.paragraph(&runs(spans, false, INK), 10.5, 0.0, 1.45, None);
                w.y -= 7.0;
            }
            Block::Item(n, spans) => {
                let marker = n.map(|n| format!("{n}.")).unwrap_or_else(|| "•".into());
                w.paragraph(&runs(spans, false, INK), 10.5, 18.0, 1.45, Some(&marker));
                w.y -= 3.0;
            }
            Block::Quote(spans) => {
                let top = w.y;
                let italic: Vec<Span> = spans
                    .iter()
                    .map(|s| Span {
                        italic: true,
                        ..s.clone()
                    })
                    .collect();
                w.paragraph(
                    &runs(&italic, false, (0.33, 0.33, 0.38)),
                    10.5,
                    16.0,
                    1.45,
                    None,
                );
                if w.y < top {
                    w.ops.push_str(&format!(
                        "q 0.36 0.36 1 rg {:.2} {:.2} 2.5 {:.2} re f Q\n",
                        w.margin,
                        w.y - 3.0,
                        top - w.y
                    ));
                }
                w.y -= 8.0;
            }
            Block::Code(code) => {
                let size = 9.0;
                for line in code.split('\n') {
                    w.ensure(size * 1.5);
                    w.ops.push_str(&format!(
                        "q 0.955 0.955 0.97 rg {:.2} {:.2} {:.2} {:.2} re f Q\n",
                        w.margin - 6.0,
                        w.y - size * 1.5,
                        w.width() + 12.0,
                        size * 1.5
                    ));
                    w.paragraph(
                        &[Run {
                            face: Face::Mono,
                            text: line.replace('\t', "    "),
                            color: INK,
                        }],
                        size,
                        0.0,
                        1.5,
                        None,
                    );
                }
                w.y -= 9.0;
            }
            Block::Rule => {
                w.ensure(20.0);
                w.y -= 8.0;
                w.ops.push_str(&format!(
                    "q 0.8 0.8 0.85 RG 0.75 w {:.2} {:.2} m {:.2} {:.2} l S Q\n",
                    w.margin,
                    w.y,
                    w.size.0 - w.margin,
                    w.y
                ));
                w.y -= 12.0;
            }
            Block::PageBreak => w.new_page(),
        }
    }
    let pages = w.finish();

    let mut pdf = Document::with_version("1.7");
    let pages_id = pdf.new_object_id();
    let fonts = [
        ("F1", "Helvetica"),
        ("F2", "Helvetica-Bold"),
        ("F3", "Helvetica-Oblique"),
        ("F4", "Helvetica-BoldOblique"),
        ("F5", "Courier"),
    ];
    let mut font_dict = Dictionary::new();
    for (key, base) in fonts {
        let id = pdf.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => base, "Encoding" => "WinAnsiEncoding" });
        font_dict.set(key, id);
    }
    let resources = pdf.add_object(dictionary! { "Font" => font_dict });
    let mut kids = Vec::new();
    for ops in pages {
        let content = pdf.add_object(Stream::new(Dictionary::new(), ops.into_bytes()));
        kids.push(Object::Reference(pdf.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => content, "Resources" => resources,
            "MediaBox" => vec![0.into(), 0.into(), Object::Real(A4.0), Object::Real(A4.1)],
        })));
    }
    finish_pdf(pdf, pages_id, kids, output)
}

fn finish_pdf(
    mut pdf: Document,
    pages_id: ObjectId,
    kids: Vec<Object>,
    output: &Path,
) -> Result<()> {
    let count = kids.len() as i64;
    pdf.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }),
    );
    let catalog = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    pdf.trailer.set("Root", catalog);
    let info = pdf.add_object(dictionary! { "Producer" => Object::string_literal("Forma") });
    pdf.trailer.set("Info", info);
    pdf.compress();
    pdf.save(output)?;
    Ok(())
}

/// One picture per page, as JPEG (pictures with transparency are flattened onto white).
pub fn images_to_pdf(
    images: &[PathBuf],
    size: PageSize,
    margin: f64,
    output: &Path,
    ctx: &Ctx,
) -> Result<()> {
    let mut pdf = Document::with_version("1.7");
    let pages_id = pdf.new_object_id();
    let mut kids = Vec::new();
    for (i, path) in images.iter().enumerate() {
        ctx.check()?;
        let img = crate::picture::load(path)?;
        let rgb = crate::picture::flatten(&img, image::Rgb([255, 255, 255]));
        let (iw, ih) = (rgb.width() as f64, rgb.height() as f64);
        let jpeg = crate::picture::jpeg_bytes(
            &image::DynamicImage::ImageRgb8(rgb),
            ctx.settings.quality.max(70),
        )?;
        let xobj = pdf.add_object(Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => iw as i64, "Height" => ih as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode" },
            jpeg,
        ));
        // Pictures at 72 dpi in points; "fit" keeps the native size.
        let (pw, ph) = match size {
            PageSize::Fit => (iw + 2.0 * margin, ih + 2.0 * margin),
            PageSize::A4 => {
                if iw > ih {
                    (A4.1, A4.0)
                } else {
                    A4
                }
            }
            PageSize::Letter => {
                if iw > ih {
                    (LETTER.1, LETTER.0)
                } else {
                    LETTER
                }
            }
        };
        let scale = ((pw - 2.0 * margin) / iw).min((ph - 2.0 * margin) / ih);
        let (dw, dh) = (iw * scale, ih * scale);
        let ops = format!(
            "q {dw:.3} 0 0 {dh:.3} {:.3} {:.3} cm /Im0 Do Q",
            (pw - dw) / 2.0,
            (ph - dh) / 2.0
        );
        let content = pdf.add_object(Stream::new(Dictionary::new(), ops.into_bytes()));
        kids.push(Object::Reference(pdf.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => content,
            "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => xobj } },
            "MediaBox" => vec![0.into(), 0.into(), Object::Real(pw), Object::Real(ph)],
        })));
        ctx.progress((i + 1) as f64 / images.len() as f64);
    }
    finish_pdf(pdf, pages_id, kids, output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::from_markdown;

    fn sample(dir: &Path, name: &str, pages: usize) -> PathBuf {
        let md: Vec<String> = (1..=pages)
            .map(|p| format!("# Page {p}\n\nBody text for page {p}."))
            .collect();
        let path = dir.join(name);
        write_document(
            &from_markdown(&md.join("\n\n<div style=\"page-break-after: always\"></div>\n\n")),
            &path,
        )
        .unwrap();
        path
    }

    #[test]
    fn writes_readable_text() {
        let dir = tempfile::tempdir().unwrap();
        let path = sample(dir.path(), "a.pdf", 2);
        assert_eq!(page_count(&path).unwrap(), 2);
        let text = page_texts(&path).unwrap();
        assert!(text[1].contains("page 2"), "{text:?}");
    }

    #[test]
    fn long_text_wraps_and_paginates() {
        let dir = tempfile::tempdir().unwrap();
        let para = "word ".repeat(4000);
        let path = dir.path().join("long.pdf");
        write_document(&from_markdown(&para), &path).unwrap();
        assert!(page_count(&path).unwrap() > 3);
    }

    #[test]
    fn merge_split_and_arrange() {
        let dir = tempfile::tempdir().unwrap();
        let a = sample(dir.path(), "a.pdf", 2);
        let b = sample(dir.path(), "b.pdf", 3);
        let merged = dir.path().join("m.pdf");
        merge(&[a.clone(), b.clone()], &merged).unwrap();
        assert_eq!(page_count(&merged).unwrap(), 5);

        let arranged = dir.path().join("r.pdf");
        assemble(
            std::slice::from_ref(&merged),
            &[
                Pick {
                    source: 0,
                    page: 4,
                    rotate: 90,
                },
                Pick {
                    source: 0,
                    page: 0,
                    rotate: 0,
                },
            ],
            &arranged,
        )
        .unwrap();
        let doc = Document::load(&arranged).unwrap();
        let first = *doc.get_pages().values().next().unwrap();
        assert_eq!(
            doc.get_dictionary(first)
                .unwrap()
                .get(b"Rotate")
                .unwrap()
                .as_i64()
                .unwrap(),
            90
        );
        let t = page_texts(&arranged).unwrap();
        assert!(t[0].contains("page 3"), "{t:?}");

        let parts = split(&merged, "1-2, 4-", &Ctx::quiet()).unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(page_count(&parts[1]).unwrap(), 2);
    }

    #[test]
    fn ranges() {
        assert_eq!(
            parse_ranges("1-2, 4-", 5).unwrap(),
            vec![vec![0, 1], vec![3, 4]]
        );
        assert_eq!(parse_ranges("", 2).unwrap(), vec![vec![0], vec![1]]);
        assert!(parse_ranges("3-9", 4).is_err());
    }

    #[test]
    fn markup_adds_content() {
        let dir = tempfile::tempdir().unwrap();
        let a = sample(dir.path(), "a.pdf", 1);
        let out = dir.path().join("marked.pdf");
        markup(
            &a,
            &[
                Mark::Highlight {
                    page: 0,
                    x: 0.1,
                    y: 0.1,
                    w: 0.5,
                    h: 0.05,
                    color: "#ffd400".into(),
                },
                Mark::Text {
                    page: 0,
                    x: 0.1,
                    y: 0.5,
                    size: 0.03,
                    text: "Approved".into(),
                    color: "#d00000".into(),
                },
                Mark::Ink {
                    page: 0,
                    points: vec![[0.1, 0.6], [0.3, 0.7]],
                    color: "#0000ff".into(),
                    width: 2.0,
                },
            ],
            &out,
        )
        .unwrap();
        assert!(page_texts(&out).unwrap()[0].contains("Approved"));
    }
}
