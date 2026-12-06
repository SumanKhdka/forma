//! End-to-end: builds a fixture in every format, runs every conversion route and every tool, and
//! checks each produced a readable result. Media routes need FFmpeg; HEIC (and reading AVIF) need
//! the system's codecs (macOS, or Windows with the HEIF/AV1 extensions); PDF rendering needs
//! PDFium (scripts/fetch-pdfium.sh). Missing helpers skip their routes loudly.

use forma_core::pdf::{Mark, Pick};
use forma_core::picture::{Region, Turn};
use forma_core::tools::{ToolRequest, run};
use forma_core::{Ctx, Family, Format, Settings, convert::convert, external};
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;

struct Kit {
    dir: tempfile::TempDir,
    ffmpeg: bool,
    heic: bool,
    avif: bool,
    pdfium: bool,
    ocr: bool,
}

impl Kit {
    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn can(&self, from: Format, to: Format) -> bool {
        let media = |f: Format| {
            matches!(f.family(), Family::Sound | Family::Movie)
                || (f == Format::Gif && from == Format::Gif && to.family() == Family::Movie)
        };
        if (media(from) || media(to)) && !self.ffmpeg {
            return false;
        }
        if (from == Format::Heic || to == Format::Heic) && !self.heic {
            return false;
        }
        if from == Format::Avif && !self.avif {
            return false;
        }
        if from.family() == Family::Page && to.family() == Family::Picture && !self.pdfium {
            return false;
        }
        if from.family() == Family::Picture && to == Format::Txt && !self.ocr {
            return false;
        }
        true
    }
}

fn ctx(dir: &Path) -> Ctx {
    let settings = Settings {
        output_spot: forma_core::context::OutputSpot::Custom,
        custom_folder: Some(dir.to_path_buf()),
        ..Default::default()
    };
    Ctx::new(settings, CancellationToken::new(), |_| {})
}

fn ffmpeg(args: &[&str]) {
    let ok = std::process::Command::new(external::find("ffmpeg", None).unwrap())
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(args)
        .status()
        .unwrap()
        .success();
    assert!(ok, "fixture: ffmpeg {args:?}");
}

async fn fixtures(kit: &Kit) -> Vec<PathBuf> {
    let c = ctx(kit.dir.path());
    let mut out = Vec::new();
    let md = kit.path("Sample.md");
    std::fs::write(&md, "# Forma sample\n\nHello from **Forma**, with *style* and a [link](https://example.com).\n\n- first\n- second\n\n```\nlet x = 42;\n```\n").unwrap();
    out.push(md.clone());
    for target in [
        Format::Html,
        Format::Docx,
        Format::Rtf,
        Format::Txt,
        Format::Pdf,
    ] {
        let made = convert(&md, target, &c).await.unwrap();
        out.push(made[0].clone());
    }
    std::fs::write(
        kit.path("Sample.srt"),
        "1\n00:00:00,500 --> 00:00:01,500\nHello\n\n2\n00:00:01,600 --> 00:00:02,000\nWorld\n",
    )
    .unwrap();
    std::fs::write(
        kit.path("Sample.vtt"),
        "WEBVTT\n\n00:00.500 --> 00:01.500\nHello\n",
    )
    .unwrap();
    out.extend([kit.path("Sample.srt"), kit.path("Sample.vtt")]);

    // A picture with legible text so text recognition has something to read.
    let picture = kit.path("Picture.png");
    let rendered = if kit.pdfium {
        let pdf = kit.path("Big.pdf");
        forma_core::document::write(
            &forma_core::document::from_markdown("# HELLO FORMA"),
            Format::Pdf,
            &pdf,
        )
        .unwrap();
        forma_core::pdf::render_page(&pdf, 0, 900)
            .unwrap()
            .crop_imm(0, 0, 900, 260)
    } else {
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(300, 200, |x, y| {
            image::Rgba([(x % 255) as u8, (y % 255) as u8, 90, 255])
        }))
    };
    rendered.save(&picture).unwrap();
    out.push(picture.clone());
    for f in Format::ALL
        .into_iter()
        .filter(|f| f.family() == Family::Picture && *f != Format::Png && *f != Format::Svg)
    {
        if f == Format::Heic && !kit.heic {
            continue;
        }
        let target = kit.path(&format!("Picture.{}", f.ext()));
        forma_core::picture::save(&rendered, &target, f, &Settings::default()).unwrap();
        out.push(target);
    }
    std::fs::write(kit.path("Vector.svg"), r##"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="80"><rect width="240" height="80" fill="#ffffff"/><text x="20" y="55" font-family="Helvetica, Arial, sans-serif" font-size="40" fill="#000">FORMA</text></svg>"##).unwrap();
    out.push(kit.path("Vector.svg"));

    if kit.ffmpeg {
        let wav = kit.path("Sound.wav");
        ffmpeg(&[
            "-f",
            "lavfi",
            "-i",
            "sine=f=440:d=2",
            "-ac",
            "2",
            wav.to_str().unwrap(),
        ]);
        out.push(wav.clone());
        for f in Format::ALL
            .into_iter()
            .filter(|f| f.family() == Family::Sound && *f != Format::Wav)
        {
            out.push(
                convert(&wav, f, &c)
                    .await
                    .unwrap_or_else(|e| panic!("fixture {f:?}: {e}"))[0]
                    .clone(),
            );
        }
        let mp4 = kit.path("Movie.mp4");
        ffmpeg(&[
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=320x240:rate=15:d=2",
            "-f",
            "lavfi",
            "-i",
            "sine=f=330:d=2",
            "-shortest",
            "-pix_fmt",
            "yuv420p",
            mp4.to_str().unwrap(),
        ]);
        out.push(mp4.clone());
        for f in Format::ALL
            .into_iter()
            .filter(|f| f.family() == Family::Movie && *f != Format::Mp4)
        {
            out.push(
                convert(&mp4, f, &c)
                    .await
                    .unwrap_or_else(|e| panic!("fixture {f:?}: {e}"))[0]
                    .clone(),
            );
        }
    }
    out
}

fn kit() -> Kit {
    let pdfium = forma_core::pdf::has_renderer();
    let kit = Kit {
        dir: tempfile::tempdir().unwrap(),
        ffmpeg: external::find("ffmpeg", None).is_some(),
        heic: forma_core::picture::can_read(Format::Heic)
            && forma_core::picture::can_write(Format::Heic),
        avif: forma_core::picture::can_read(Format::Avif),
        pdfium,
        ocr: forma_core::picture::can_recognize_text() && pdfium,
    };
    for (name, ok) in [
        ("FFmpeg", kit.ffmpeg),
        ("HEIC", kit.heic),
        ("Reading AVIF", kit.avif),
        ("PDFium", kit.pdfium),
        ("OCR", kit.ocr),
    ] {
        if !ok {
            eprintln!("⚠︎ {name} unavailable: its routes are skipped");
        }
    }
    kit
}

#[tokio::test(flavor = "multi_thread")]
async fn every_route_converts() {
    let kit = kit();
    let sources = fixtures(&kit).await;
    let out = tempfile::tempdir().unwrap();
    let c = ctx(out.path());
    let (mut done, mut skipped, mut failures) = (0, 0, Vec::new());
    for source in &sources {
        let from = Format::detect(source).unwrap();
        for to in from.targets() {
            if !kit.can(from, to) {
                skipped += 1;
                continue;
            }
            match convert(source, to, &c).await {
                Ok(files) => {
                    assert!(!files.is_empty());
                    for f in &files {
                        let size = if f.is_dir() {
                            std::fs::read_dir(f).unwrap().count() as u64
                        } else {
                            forma_core::files::size(f)
                        };
                        if size == 0 {
                            failures.push(format!("{from:?} → {to:?}: empty output"));
                        }
                    }
                    done += 1;
                }
                Err(e) => failures.push(format!("{from:?} → {to:?}: {e}")),
            }
        }
    }
    eprintln!(
        "routes: {done} converted, {skipped} skipped, {} failed (of {})",
        failures.len(),
        Format::route_count()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn every_tool_runs() {
    let kit = kit();
    let sources = fixtures(&kit).await;
    let find = |name: &str| {
        sources
            .iter()
            .find(|p| p.file_name().unwrap() == name)
            .unwrap_or_else(|| panic!("no fixture {name}"))
            .clone()
    };
    let out = tempfile::tempdir().unwrap();
    let c = ctx(out.path());
    let png = find("Picture.png");
    let jpg = find("Picture.jpg");
    let pdf = find("Sample.pdf");
    let region = Region {
        x: 0.1,
        y: 0.1,
        w: 0.5,
        h: 0.5,
    };

    let mut requests = vec![
        ToolRequest::Compress {
            files: vec![jpg.clone(), png.clone(), pdf.clone(), find("Sample.md")],
            max_height: None,
        },
        ToolRequest::Metadata {
            files: vec![jpg.clone(), png.clone(), pdf.clone()],
            tags: Default::default(),
            strip: true,
        },
        ToolRequest::Tune {
            files: vec![png.clone()],
            settings: forma_core::picture::Tune {
                contrast: 0.3,
                saturation: -0.2,
                ..Default::default()
            },
        },
        ToolRequest::Backdrop {
            files: vec![jpg.clone()],
            settings: Default::default(),
        },
        ToolRequest::CropPicture {
            file: png.clone(),
            region,
        },
        ToolRequest::RedactPicture {
            file: png.clone(),
            regions: vec![region],
            style: forma_core::picture::Redaction::Pixelate,
        },
        ToolRequest::Resize {
            files: vec![png.clone(), jpg.clone()],
            settings: forma_core::picture::Resize {
                percent: Some(50.0),
                ..Default::default()
            },
        },
        ToolRequest::Rotate {
            files: vec![png.clone()],
            turn: Turn {
                quarter_turns: 1,
                flip_horizontal: true,
                ..Default::default()
            },
        },
        ToolRequest::ImagesToPdf {
            files: vec![png.clone(), jpg.clone()],
            page_size: forma_core::pdf::PageSize::A4,
            margin: 24.0,
        },
        ToolRequest::Collage {
            files: vec![png.clone(), jpg.clone(), find("Vector.svg")],
            settings: Default::default(),
            format: Format::Jpg,
        },
        ToolRequest::MergePdf {
            files: vec![pdf.clone(), pdf.clone()],
        },
        ToolRequest::PagesPdf {
            files: vec![pdf.clone()],
            picks: vec![Pick {
                source: 0,
                page: 0,
                rotate: 180,
            }],
        },
        ToolRequest::SplitPdf {
            file: pdf.clone(),
            ranges: String::new(),
        },
        ToolRequest::MarkupPdf {
            file: pdf.clone(),
            marks: vec![Mark::Box {
                page: 0,
                x: 0.1,
                y: 0.1,
                w: 0.2,
                h: 0.1,
                color: "#000000".into(),
                filled: true,
            }],
        },
        ToolRequest::Duplicate {
            files: vec![png.clone()],
        },
        ToolRequest::Checksum {
            files: vec![png.clone(), pdf.clone()],
        },
        ToolRequest::Zip {
            files: vec![png.clone(), pdf.clone()],
        },
    ];
    if kit.ffmpeg {
        let mp4 = find("Movie.mp4");
        let mp3 = find("Sound.mp3");
        let wav = find("Sound.wav");
        requests.extend([
            ToolRequest::Compress {
                files: vec![mp4.clone(), wav.clone()],
                max_height: Some(120),
            },
            ToolRequest::Metadata {
                files: vec![mp3.clone()],
                tags: [("title".to_string(), "Forma".to_string())].into(),
                strip: false,
            },
            ToolRequest::TrimVideo {
                file: mp4.clone(),
                start: 0.5,
                end: 1.5,
                fade_in: 0.2,
                fade_out: 0.2,
            },
            ToolRequest::CropVideo {
                file: mp4.clone(),
                region,
            },
            ToolRequest::Speed {
                file: mp4.clone(),
                factor: 2.0,
                keep_audio: true,
            },
            ToolRequest::Join {
                files: vec![mp4.clone(), find("Movie.mov")],
            },
            ToolRequest::Frames {
                file: mp4.clone(),
                every: 0.5,
                format: Format::Jpg,
            },
            ToolRequest::SplitVideo {
                file: mp4.clone(),
                cuts: vec![],
                parts: Some(2),
            },
            ToolRequest::RedactVideo {
                file: mp4.clone(),
                regions: vec![region],
                style: forma_core::picture::Redaction::Blur,
                window: Some((0.0, 1.0)),
            },
            ToolRequest::RedactVideo {
                file: mp4.clone(),
                regions: vec![region],
                style: forma_core::picture::Redaction::Black,
                window: None,
            },
            ToolRequest::Normalize {
                files: vec![mp3.clone()],
                loudness: -16.0,
            },
            ToolRequest::Visualize {
                file: wav.clone(),
                style: forma_core::media::Visual::Bars,
                color: "#4b45f2".into(),
                width: 320,
                height: 180,
            },
            ToolRequest::TrimAudio {
                file: mp3.clone(),
                start: 0.2,
                end: 1.2,
                fade_in: 0.0,
                fade_out: 0.3,
            },
            ToolRequest::Channels {
                files: vec![wav.clone()],
                mode: forma_core::media::Channels::Swap,
            },
            ToolRequest::Bleep {
                file: mp3.clone(),
                ranges: vec![(0.5, 1.0)],
                tone: true,
            },
            ToolRequest::Bleep {
                file: mp4.clone(),
                ranges: vec![(0.5, 1.0)],
                tone: false,
            },
        ]);
    }
    let mut failures = Vec::new();
    for r in requests {
        let title = r.title();
        match run(r, &c).await {
            Ok(o) => {
                if o.outputs.is_empty() && o.text.is_none() {
                    failures.push(format!("{title}: nothing produced"));
                }
                for f in &o.outputs {
                    if !f.exists() {
                        failures.push(format!("{title}: {} missing", f.display()));
                    }
                }
            }
            Err(e) => failures.push(format!("{title}: {e}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_stops_ffmpeg_and_cleans_up() {
    let Some(_) = external::find("ffmpeg", None) else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("long.wav");
    ffmpeg(&["-f", "lavfi", "-i", "sine=d=600", wav.to_str().unwrap()]);
    let cancel = CancellationToken::new();
    let c = Ctx::new(Settings::default(), cancel.clone(), |_| {});
    let trigger = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        trigger.cancel();
    });
    let started = std::time::Instant::now();
    let r = convert(&wav, Format::Flac, &c).await;
    assert!(matches!(r, Err(forma_core::Error::Cancelled)), "{r:?}");
    assert!(started.elapsed().as_secs() < 5);
    assert!(!dir.path().join("long.flac").exists());
}
