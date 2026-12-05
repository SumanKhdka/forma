//! Audio and video through FFmpeg, with progress from `-progress pipe:1` and cancellation that
//! kills the process.

use crate::context::Squeeze;
use crate::error::{Error, Result};
use crate::external;
use crate::picture::{Redaction, Region};
use crate::{Ctx, Family, Format};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn p(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Seconds with millisecond precision, as FFmpeg expects.
pub fn secs(t: f64) -> String {
    format!("{:.3}", t.max(0.0))
}

/// "75", "1:15", "1:15.5" or "0:01:15" → seconds.
pub fn parse_clock(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    parts.iter().try_fold(0.0, |acc, part| {
        part.trim()
            .parse::<f64>()
            .ok()
            .filter(|v| *v >= 0.0)
            .map(|v| acc * 60.0 + v)
    })
}

pub fn clock(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "–".into();
    }
    let total = seconds.floor() as u64;
    let tenths = ((seconds - total as f64) * 10.0) as u64;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}.{tenths}")
    } else {
        format!("{m}:{s:02}.{tenths}")
    }
}

// MARK: Probing

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub duration: f64,
    pub has_video: bool,
    pub has_audio: bool,
    pub width: u32,
    pub height: u32,
    pub tags: BTreeMap<String, String>,
    /// Human-readable rows for the Info panel.
    pub summary: Vec<(String, String)>,
}

pub async fn probe(path: &Path, ctx: &Ctx) -> Result<Probe> {
    let Some(ffprobe) = external::ffprobe(ctx) else {
        return probe_with_ffmpeg(path, ctx).await;
    };
    let args: Vec<String> = [
        "-v",
        "error",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
    ]
    .iter()
    .map(|s| s.to_string())
    .chain([p(path)])
    .collect();
    let out = external::run(&ffprobe, &args, ctx, None)
        .await
        .map_err(|e| match e {
            Error::Cancelled => e,
            _ => Error::msg(format!(
                "Couldn't read {} as media.",
                crate::error::file_name(path)
            )),
        })?;
    let json: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let mut pr = Probe::default();
    let format = &json["format"];
    pr.duration = format["duration"]
        .as_str()
        .and_then(|d| d.parse().ok())
        .unwrap_or(0.0);
    if let Some(tags) = format["tags"].as_object() {
        pr.tags = tags
            .iter()
            .filter_map(|(k, v)| v.as_str().map(|v| (k.to_lowercase(), v.to_string())))
            .collect();
    }
    if let Some(name) = format["format_long_name"].as_str() {
        pr.summary.push(("Container".into(), name.into()));
    }
    if pr.duration > 0.0 {
        pr.summary.push(("Duration".into(), clock(pr.duration)));
    }
    if let Some(rate) = format["bit_rate"]
        .as_str()
        .and_then(|r| r.parse::<f64>().ok())
    {
        pr.summary.push((
            "Bit rate".into(),
            format!("{} kb/s", (rate / 1000.0).round()),
        ));
    }
    for s in json["streams"].as_array().into_iter().flatten() {
        let codec = s["codec_long_name"]
            .as_str()
            .or(s["codec_name"].as_str())
            .unwrap_or("?");
        match s["codec_type"].as_str() {
            Some("video")
                if !pr.has_video && s["disposition"]["attached_pic"].as_i64() != Some(1) =>
            {
                pr.has_video = true;
                pr.width = s["width"].as_u64().unwrap_or(0) as u32;
                pr.height = s["height"].as_u64().unwrap_or(0) as u32;
                pr.summary.push((
                    "Video".into(),
                    format!("{codec}, {}×{}", pr.width, pr.height),
                ));
            }
            Some("audio") if !pr.has_audio => {
                pr.has_audio = true;
                let rate = s["sample_rate"].as_str().unwrap_or("?");
                let ch = s["channels"].as_i64().unwrap_or(0);
                pr.summary
                    .push(("Audio".into(), format!("{codec}, {rate} Hz, {ch} ch")));
            }
            _ => {}
        }
    }
    Ok(pr)
}

/// Without ffprobe, read what `ffmpeg -i` prints.
async fn probe_with_ffmpeg(path: &Path, ctx: &Ctx) -> Result<Probe> {
    let ffmpeg = external::ffmpeg(ctx)?;
    let args = vec!["-hide_banner".into(), "-i".into(), p(path)];
    // Exits non-zero ("no output file"), which is expected; the details are on stderr.
    let full = tokio::process::Command::new(&ffmpeg)
        .args(&args)
        .kill_on_drop(true)
        .output()
        .await?;
    ctx.check()?;
    let info = String::from_utf8_lossy(&full.stderr).into_owned();
    let mut pr = Probe::default();
    if let Some(d) = regex::Regex::new(r"Duration: (\d+):(\d+):([\d.]+)")
        .unwrap()
        .captures(&info)
    {
        pr.duration = d[1].parse::<f64>().unwrap_or(0.0) * 3600.0
            + d[2].parse::<f64>().unwrap_or(0.0) * 60.0
            + d[3].parse::<f64>().unwrap_or(0.0);
    }
    let size = regex::Regex::new(r", (\d{2,5})x(\d{2,5})").unwrap();
    for line in info.lines().filter(|l| l.contains("Stream #")) {
        if line.contains("Video:") && !line.contains("attached pic") && !pr.has_video {
            pr.has_video = true;
            if let Some(c) = size.captures(line) {
                pr.width = c[1].parse().unwrap_or(0);
                pr.height = c[2].parse().unwrap_or(0);
            }
        }
        if line.contains("Audio:") {
            pr.has_audio = true;
        }
    }
    if !pr.has_video && !pr.has_audio {
        return Err(Error::msg(format!(
            "Couldn't read {} as media.",
            crate::error::file_name(path)
        )));
    }
    pr.summary.push(("Duration".into(), clock(pr.duration)));
    Ok(pr)
}

// MARK: Running FFmpeg

/// Runs FFmpeg, mapping its progress onto 0…1 using the expected output duration.
pub async fn ffmpeg(args: Vec<String>, duration: f64, ctx: &Ctx) -> Result<()> {
    let exe = external::ffmpeg(ctx)?;
    let mut full: Vec<String> = [
        "-hide_banner",
        "-nostdin",
        "-loglevel",
        "error",
        "-y",
        "-progress",
        "pipe:1",
        "-nostats",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let mut args = args;
    adapt_encoders(&mut args, &encoders(&exe));
    full.extend(args);
    let progress_ctx = ctx.clone();
    let mut on_line = move |line: &str| {
        if duration <= 0.0 {
            return;
        }
        if let Some(us) = line
            .strip_prefix("out_time_us=")
            .and_then(|v| v.trim().parse::<f64>().ok())
        {
            progress_ctx.progress(us / 1_000_000.0 / duration);
        }
    };
    external::run(&exe, &full, ctx, Some(&mut on_line))
        .await
        .map_err(|e| match e {
            Error::Message(m) if m.starts_with("ffmpeg") => {
                Error::Message(m.replacen("ffmpeg", "FFmpeg", 1))
            }
            other => other,
        })?;
    ctx.progress(1.0);
    Ok(())
}

/// The encoders an FFmpeg binary was built with, read once per binary. Empty if unknown.
fn encoders(exe: &Path) -> std::sync::Arc<std::collections::HashSet<String>> {
    use std::collections::{HashMap, HashSet};
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<HashSet<String>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(known) = cache.lock().unwrap().get(exe) {
        return known.clone();
    }
    let listed = std::process::Command::new(exe)
        .args(["-hide_banner", "-encoders"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let set: HashSet<String> = listed
        .lines()
        .skip_while(|l| !l.trim_start().starts_with("------"))
        .skip(1)
        .filter_map(|l| l.split_whitespace().nth(1).map(str::to_string))
        .collect();
    let set = Arc::new(set);
    cache.lock().unwrap().insert(exe.to_path_buf(), set.clone());
    set
}

/// Swaps encoders this FFmpeg build lacks for ones it has. Slimmed-down builds (such as
/// recent Homebrew bottles) can miss libvorbis or libopus, while FFmpeg's own encoders
/// for those formats are always there.
fn adapt_encoders(args: &mut Vec<String>, have: &std::collections::HashSet<String>) {
    if have.is_empty() {
        return;
    }
    let mut i = 0;
    while i + 1 < args.len() {
        if matches!(args[i].as_str(), "-c:a" | "-c:v") && !have.contains(&args[i + 1]) {
            let options: &[(&str, &[&str])] = match args[i + 1].as_str() {
                // FFmpeg's own Vorbis and Opus encoders are marked experimental and are
                // limited to stereo / 48 kHz.
                "libvorbis" => &[("vorbis", &["-strict", "-2", "-ac", "2"])],
                "libopus" => &[("opus", &["-strict", "-2", "-ar", "48000"])],
                "libx264" => &[
                    ("h264_videotoolbox", &["-q:v", "65"]),
                    ("mpeg4", &["-q:v", "3"]),
                ],
                "libvpx-vp9" => &[("libvpx", &[])],
                "libmp3lame" => &[("mp3_mf", &[])],
                _ => &[],
            };
            if let Some((name, extra)) = options.iter().find(|(n, _)| have.contains(*n)) {
                args[i + 1] = name.to_string();
                for (k, e) in extra.iter().enumerate() {
                    args.insert(i + 2 + k, e.to_string());
                }
            }
        }
        i += 1;
    }
}

const EVEN: &str = "scale=trunc(iw/2)*2:trunc(ih/2)*2";

/// Codec arguments for writing `format`. With `video == false` any picture stream is dropped.
/// The returned list never contains a video filter; callers add `-vf` themselves.
pub fn encoder_args(format: Format, video: bool, squeeze: Option<Squeeze>) -> Vec<String> {
    let crf = squeeze.map(|s| s.video_crf());
    let kbps = squeeze.map(|s| s.audio_kbps());
    let v = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut args = match format {
        Format::Mp4 | Format::Mov | Format::Mkv => {
            if !video {
                return v(&[
                    "-vn",
                    "-c:a",
                    "aac",
                    "-b:a",
                    &format!("{}k", kbps.unwrap_or(192)),
                ]);
            }
            let mut a = v(&[
                "-c:v",
                "libx264",
                "-preset",
                "medium",
                "-crf",
                &crf.unwrap_or(20).to_string(),
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-b:a",
                &format!("{}k", kbps.unwrap_or(160)),
            ]);
            if format != Format::Mkv {
                a.extend(v(&["-movflags", "+faststart"]));
            }
            a
        }
        Format::Webm if video => v(&[
            "-pix_fmt",
            "yuv420p",
            "-c:v",
            "libvpx-vp9",
            "-crf",
            &crf.map(|c| c + 8).unwrap_or(32).to_string(),
            "-b:v",
            "0",
            "-row-mt",
            "1",
            "-deadline",
            "good",
            "-cpu-used",
            "4",
            "-c:a",
            "libopus",
            "-b:a",
            &format!("{}k", kbps.unwrap_or(128)),
        ]),
        Format::Webm => v(&[
            "-vn",
            "-c:a",
            "libopus",
            "-b:a",
            &format!("{}k", kbps.unwrap_or(128)),
        ]),
        Format::Avi => v(&[
            "-c:v",
            "mpeg4",
            "-q:v",
            "4",
            "-c:a",
            "libmp3lame",
            "-q:a",
            "3",
        ]),
        Format::Wmv => v(&["-c:v", "wmv2", "-q:v", "4", "-c:a", "wmav2", "-b:a", "192k"]),
        Format::Gif => v(&["-an"]),
        Format::Mp3 => match kbps {
            Some(k) => v(&["-vn", "-c:a", "libmp3lame", "-b:a", &format!("{k}k")]),
            None => v(&["-vn", "-c:a", "libmp3lame", "-q:a", "2"]),
        },
        Format::M4a => v(&[
            "-vn",
            "-c:a",
            "aac",
            "-b:a",
            &format!("{}k", kbps.unwrap_or(192)),
        ]),
        Format::Wav => v(&["-vn", "-c:a", "pcm_s16le"]),
        Format::Aiff => v(&["-vn", "-c:a", "pcm_s16be"]),
        Format::Flac => v(&["-vn", "-c:a", "flac"]),
        Format::Ogg => match kbps {
            Some(k) => v(&["-vn", "-c:a", "libvorbis", "-b:a", &format!("{k}k")]),
            None => v(&["-vn", "-c:a", "libvorbis", "-q:a", "5"]),
        },
        Format::Opus => v(&[
            "-vn",
            "-c:a",
            "libopus",
            "-b:a",
            &format!("{}k", kbps.unwrap_or(128)),
        ]),
        Format::Wma => v(&[
            "-vn",
            "-c:a",
            "wmav2",
            "-b:a",
            &format!("{}k", kbps.unwrap_or(192)),
        ]),
        _ => Vec::new(),
    };
    if !video {
        args.retain(|a| a != "-movflags" && a != "+faststart");
    }
    args
}

/// The video filter a format needs: even sizes for most codecs, a palette for GIF.
fn video_filter(format: Format, extra: Option<&str>) -> (String, String) {
    let pre = extra.map(|e| format!("{e},")).unwrap_or_default();
    if format == Format::Gif {
        (
            "-filter_complex".into(),
            format!(
                "{pre}fps=12,scale='min(720,iw)':-2:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=sierra2_4a"
            ),
        )
    } else {
        ("-vf".into(), format!("{pre}{EVEN}"))
    }
}

fn output_format(output: &Path, fallback: Format) -> Format {
    Format::detect(output).unwrap_or(fallback)
}

// MARK: Conversion

pub async fn convert(
    source: &Path,
    from: Format,
    target: Format,
    output: &Path,
    ctx: &Ctx,
) -> Result<()> {
    let pr = probe(source, ctx).await?;
    let wants_video = target.family() == Family::Movie || target == Format::Gif;
    let name = crate::error::file_name(source);
    if wants_video && !pr.has_video && from != Format::Gif {
        return Err(Error::msg(format!("{name} has no video track.")));
    }
    if !wants_video && !pr.has_audio {
        return Err(Error::msg(format!("{name} has no audio track.")));
    }
    let mut args = vec!["-i".into(), p(source)];
    if wants_video {
        let (flag, filter) = video_filter(target, None);
        args.extend([flag, filter]);
    } else {
        args.extend(["-map".into(), "0:a:0".into()]);
    }
    args.extend(encoder_args(target, wants_video, None));
    args.push(p(output));
    ffmpeg(args, pr.duration, ctx).await
}

// MARK: Video tools

pub async fn trim(
    source: &Path,
    start: f64,
    end: f64,
    fade_in: f64,
    fade_out: f64,
    output: &Path,
    ctx: &Ctx,
) -> Result<()> {
    if end <= start {
        return Err(Error::msg("The end must be after the start."));
    }
    let pr = probe(source, ctx).await?;
    let length = end - start;
    let format = output_format(output, Format::Mp4);
    let mut args = vec![
        "-ss".into(),
        secs(start),
        "-t".into(),
        secs(length),
        "-i".into(),
        p(source),
    ];
    let mut af = Vec::new();
    if fade_in > 0.0 {
        af.push(format!("afade=t=in:st=0:d={fade_in}"));
    }
    if fade_out > 0.0 {
        af.push(format!(
            "afade=t=out:st={}:d={fade_out}",
            (length - fade_out).max(0.0)
        ));
    }
    if !af.is_empty() && pr.has_audio {
        args.extend(["-af".into(), af.join(",")]);
    }
    let video = pr.has_video && (format.family() == Family::Movie || format == Format::Gif);
    if video {
        let (flag, filter) = video_filter(format, None);
        args.extend([flag, filter]);
    }
    args.extend(encoder_args(format, video, None));
    args.push(p(output));
    ffmpeg(args, length, ctx).await
}

async fn reencode(
    source: &Path,
    filter: &str,
    audio_filter: Option<&str>,
    output: &Path,
    pr: &Probe,
    duration: f64,
    ctx: &Ctx,
) -> Result<()> {
    let format = output_format(output, Format::Mp4);
    let (flag, graph) = video_filter(format, Some(filter));
    let mut args = vec!["-i".into(), p(source), flag, graph];
    match audio_filter {
        Some(af) if pr.has_audio => args.extend(["-af".into(), af.into()]),
        None if pr.has_audio => {}
        _ => args.push("-an".into()),
    }
    args.extend(encoder_args(format, true, None));
    args.push(p(output));
    ffmpeg(args, duration, ctx).await
}

pub async fn crop(source: &Path, r: Region, output: &Path, ctx: &Ctx) -> Result<()> {
    let pr = probe(source, ctx).await?;
    if !pr.has_video {
        return Err(Error::msg("There's no video to crop."));
    }
    let filter = format!(
        "crop=trunc(iw*{}/2)*2:trunc(ih*{}/2)*2:trunc(iw*{}):trunc(ih*{})",
        r.w, r.h, r.x, r.y
    );
    reencode(source, &filter, None, output, &pr, pr.duration, ctx).await
}

/// FFmpeg's atempo accepts 0.5…2, so larger changes chain several.
pub fn atempo_chain(factor: f64) -> String {
    let mut remaining = factor;
    let mut parts = Vec::new();
    while remaining > 2.0 {
        parts.push("atempo=2.0".to_string());
        remaining /= 2.0;
    }
    while remaining < 0.5 {
        parts.push("atempo=0.5".to_string());
        remaining /= 0.5;
    }
    parts.push(format!("atempo={remaining}"));
    parts.join(",")
}

pub async fn speed(
    source: &Path,
    factor: f64,
    keep_audio: bool,
    output: &Path,
    ctx: &Ctx,
) -> Result<()> {
    if !(0.1..=16.0).contains(&factor) {
        return Err(Error::msg("Pick a speed between 0.1× and 16×."));
    }
    let mut pr = probe(source, ctx).await?;
    if !keep_audio {
        pr.has_audio = false;
    }
    if !pr.has_video {
        // Audio files: tempo only.
        let format = output_format(output, Format::M4a);
        let mut args = vec![
            "-i".into(),
            p(source),
            "-map".into(),
            "0:a:0".into(),
            "-af".into(),
            atempo_chain(factor),
        ];
        args.extend(encoder_args(format, false, None));
        args.push(p(output));
        return ffmpeg(args, pr.duration / factor, ctx).await;
    }
    let chain = atempo_chain(factor);
    reencode(
        source,
        &format!("setpts=PTS/{factor}"),
        Some(&chain),
        output,
        &pr,
        pr.duration / factor,
        ctx,
    )
    .await
}

pub async fn join(sources: &[PathBuf], output: &Path, ctx: &Ctx) -> Result<()> {
    if sources.len() < 2 {
        return Err(Error::msg("Choose at least two videos."));
    }
    let mut probes = Vec::new();
    for s in sources {
        let pr = probe(s, ctx).await?;
        if !pr.has_video {
            return Err(Error::msg(format!(
                "{} has no video.",
                crate::error::file_name(s)
            )));
        }
        probes.push(pr);
    }
    let (w, h) = (
        (probes[0].width / 2 * 2).max(2),
        (probes[0].height / 2 * 2).max(2),
    );
    let mut inputs = Vec::new();
    for s in sources {
        inputs.extend(["-i".to_string(), p(s)]);
    }
    let mut filters = Vec::new();
    let mut labels = String::new();
    let mut next = sources.len();
    for (i, pr) in probes.iter().enumerate() {
        filters.push(format!("[{i}:v:0]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=30,format=yuv420p[v{i}]"));
        if pr.has_audio {
            filters.push(format!(
                "[{i}:a:0]aresample=48000,aformat=channel_layouts=stereo[a{i}]"
            ));
        } else {
            inputs.extend([
                "-f".into(),
                "lavfi".into(),
                "-t".into(),
                format!("{:.3}", pr.duration.max(0.1)),
                "-i".into(),
                "anullsrc=r=48000:cl=stereo".into(),
            ]);
            filters.push(format!("[{next}:a]anull[a{i}]"));
            next += 1;
        }
        labels.push_str(&format!("[v{i}][a{i}]"));
    }
    filters.push(format!("{labels}concat=n={}:v=1:a=1[v][a]", sources.len()));
    let mut args = inputs;
    args.extend([
        "-filter_complex".into(),
        filters.join(";"),
        "-map".into(),
        "[v]".into(),
        "-map".into(),
        "[a]".into(),
    ]);
    args.extend(encoder_args(output_format(output, Format::Mp4), true, None));
    args.push(p(output));
    ffmpeg(args, probes.iter().map(|p| p.duration).sum(), ctx).await
}

pub async fn frames(
    source: &Path,
    every: f64,
    format: Format,
    folder: &Path,
    ctx: &Ctx,
) -> Result<Vec<PathBuf>> {
    let pr = probe(source, ctx).await?;
    if !pr.has_video {
        return Err(Error::msg("There's no video to take frames from."));
    }
    let pattern = folder.join(format!("Frame %04d.{}", format.ext()));
    let mut args = vec![
        "-i".into(),
        p(source),
        "-vf".into(),
        format!("fps=1/{}", every.max(0.04)),
    ];
    if format == Format::Jpg {
        args.extend(["-q:v".into(), "2".into()]);
    }
    args.push(p(&pattern));
    ffmpeg(args, pr.duration, ctx).await?;
    let mut out: Vec<PathBuf> = std::fs::read_dir(folder)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == format.ext()))
        .collect();
    out.sort();
    Ok(out)
}

pub fn even_splits(duration: f64, parts: usize) -> Vec<f64> {
    if parts < 2 {
        return Vec::new();
    }
    (1..parts)
        .map(|i| duration * i as f64 / parts as f64)
        .collect()
}

pub async fn split(
    source: &Path,
    cuts: &[f64],
    parts: Option<usize>,
    ctx: &Ctx,
) -> Result<Vec<PathBuf>> {
    let pr = probe(source, ctx).await?;
    let mut cuts: Vec<f64> = match parts {
        Some(n) => even_splits(pr.duration, n),
        None => cuts.to_vec(),
    };
    cuts.retain(|c| *c > 0.0 && *c < pr.duration);
    cuts.sort_by(f64::total_cmp);
    if cuts.is_empty() {
        return Err(Error::msg("Add at least one split point inside the video."));
    }
    let mut bounds = vec![0.0];
    bounds.extend(cuts);
    bounds.push(pr.duration);
    let folder = ctx.output_folder(source, "parts")?;
    let ext = Format::detect(source)
        .filter(|f| matches!(f.family(), Family::Movie | Family::Sound))
        .unwrap_or(Format::Mp4)
        .ext();
    let segments = (bounds.len() - 1) as f64;
    let mut out = Vec::new();
    for i in 0..bounds.len() - 1 {
        let target = crate::files::claim(
            &folder,
            &crate::files::stem(source),
            &format!("part {}", i + 1),
            ext,
        );
        trim(
            source,
            bounds[i],
            bounds[i + 1],
            0.0,
            0.0,
            &target,
            &ctx.scaled(i as f64 / segments, 1.0 / segments),
        )
        .await?;
        out.push(target);
    }
    Ok(out)
}

pub async fn redact(
    source: &Path,
    regions: &[Region],
    cover: Redaction,
    window: Option<(f64, f64)>,
    output: &Path,
    ctx: &Ctx,
) -> Result<()> {
    if regions.is_empty() {
        return Err(Error::msg("Draw at least one area to hide."));
    }
    let pr = probe(source, ctx).await?;
    if !pr.has_video {
        return Err(Error::msg("There's no video to redact."));
    }
    let enable = window
        .map(|(a, b)| format!(":enable='between(t,{a},{b})'"))
        .unwrap_or_default();
    let mut graph = Vec::new();
    let mut last = "0:v".to_string();
    for (i, r) in regions.iter().enumerate() {
        // Expressions are single-quoted: an unquoted comma would end the filter.
        let (x, y) = (
            format!("'trunc(iw*{})'", r.x),
            format!("'trunc(ih*{})'", r.y),
        );
        let (w, h) = (
            format!("'max(2,trunc(iw*{}))'", r.w),
            format!("'max(2,trunc(ih*{}))'", r.h),
        );
        if cover == Redaction::Black {
            graph.push(format!(
                "[{last}]drawbox=x={x}:y={y}:w={w}:h={h}:color=black:t=fill{enable}[r{i}]"
            ));
        } else {
            let effect = if cover == Redaction::Blur {
                "boxblur=luma_radius='min(w,h)/5':luma_power=3:chroma_radius='min(cw,ch)/5':chroma_power=3"
            } else {
                "scale=iw/24:ih/24:flags=neighbor,scale=iw*24:ih*24:flags=neighbor"
            };
            let (cx, cy) = (
                format!("'trunc(in_w*{})'", r.x),
                format!("'trunc(in_h*{})'", r.y),
            );
            let (cw, ch) = (
                format!("'max(48,trunc(in_w*{}))'", r.w),
                format!("'max(48,trunc(in_h*{}))'", r.h),
            );
            graph.push(format!("[{last}]split[b{i}][s{i}]"));
            graph.push(format!("[s{i}]crop={cw}:{ch}:{cx}:{cy},{effect}[p{i}]"));
            graph.push(format!(
                "[b{i}][p{i}]overlay=x={}:y={}{enable}[r{i}]",
                x.replace("iw", "main_w"),
                y.replace("ih", "main_h")
            ));
        }
        last = format!("r{i}");
    }
    graph.push(format!("[{last}]{EVEN},format=yuv420p[out]"));
    let mut args = vec![
        "-i".into(),
        p(source),
        "-filter_complex".into(),
        graph.join(";"),
        "-map".into(),
        "[out]".into(),
    ];
    if pr.has_audio {
        args.extend(["-map".into(), "0:a:0".into()]);
    }
    args.extend(encoder_args(output_format(output, Format::Mp4), true, None));
    args.push(p(output));
    ffmpeg(args, pr.duration, ctx).await
}

// MARK: Audio tools

async fn audio_filter(source: &Path, filter: &str, output: &Path, ctx: &Ctx) -> Result<()> {
    let pr = probe(source, ctx).await?;
    if !pr.has_audio {
        return Err(Error::msg(format!(
            "{} has no audio.",
            crate::error::file_name(source)
        )));
    }
    let format = output_format(output, Format::M4a);
    let mut args = vec!["-i".into(), p(source), "-af".into(), filter.into()];
    if format.family() == Family::Movie && pr.has_video {
        args.extend([
            "-map".into(),
            "0:v:0".into(),
            "-map".into(),
            "0:a:0".into(),
            "-c:v".into(),
            "copy".into(),
        ]);
        args.extend(
            encoder_args(format, false, None)
                .into_iter()
                .filter(|a| a != "-vn"),
        );
    } else {
        args.extend(["-map".into(), "0:a:0".into()]);
        args.extend(encoder_args(format, false, None));
    }
    args.push(p(output));
    ffmpeg(args, pr.duration, ctx).await
}

pub async fn normalize(source: &Path, loudness: f64, output: &Path, ctx: &Ctx) -> Result<()> {
    audio_filter(
        source,
        &format!("loudnorm=I={}:TP=-1.5:LRA=11", loudness.clamp(-40.0, -5.0)),
        output,
        ctx,
    )
    .await
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Channels {
    Mono,
    Stereo,
    Left,
    Right,
    Swap,
}

impl Channels {
    fn filter(self) -> &'static str {
        match self {
            Channels::Mono => "pan=mono|c0=0.5*c0+0.5*c1",
            Channels::Stereo => "aformat=channel_layouts=stereo",
            Channels::Left => "pan=mono|c0=c0",
            Channels::Right => "pan=mono|c0=c1",
            Channels::Swap => "pan=stereo|c0=c1|c1=c0",
        }
    }
}

pub async fn channels(source: &Path, mode: Channels, output: &Path, ctx: &Ctx) -> Result<()> {
    audio_filter(source, mode.filter(), output, ctx).await
}

pub async fn bleep(
    source: &Path,
    ranges: &[(f64, f64)],
    tone: bool,
    output: &Path,
    ctx: &Ctx,
) -> Result<()> {
    if ranges.is_empty() {
        return Err(Error::msg("Add at least one time range."));
    }
    let pr = probe(source, ctx).await?;
    if !pr.has_audio {
        return Err(Error::msg(format!(
            "{} has no audio.",
            crate::error::file_name(source)
        )));
    }
    let cond = ranges
        .iter()
        .map(|(a, b)| format!("between(t,{a},{b})"))
        .collect::<Vec<_>>()
        .join("+");
    let format = output_format(output, Format::M4a);
    let graph = if tone {
        format!(
            "[0:a:0]volume=enable='{cond}':volume=0[m];sine=f=1000:r=48000,volume=0.25,volume=enable='not({cond})':volume=0[s];[m][s]amix=inputs=2:duration=first:normalize=0[a]"
        )
    } else {
        format!("[0:a:0]volume=enable='{cond}':volume=0[a]")
    };
    let mut args = vec![
        "-i".into(),
        p(source),
        "-filter_complex".into(),
        graph,
        "-map".into(),
        "[a]".into(),
    ];
    if format.family() == Family::Movie && pr.has_video {
        args.extend(["-map".into(), "0:v:0".into(), "-c:v".into(), "copy".into()]);
        args.extend(
            encoder_args(format, false, None)
                .into_iter()
                .filter(|a| a != "-vn"),
        );
    } else {
        args.extend(encoder_args(format, false, None));
    }
    args.push(p(output));
    ffmpeg(args, pr.duration, ctx).await
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Visual {
    Wave,
    Bars,
    Spectrum,
}

pub async fn visualize(
    source: &Path,
    style: Visual,
    color: &str,
    width: u32,
    height: u32,
    output: &Path,
    ctx: &Ctx,
) -> Result<()> {
    let pr = probe(source, ctx).await?;
    if !pr.has_audio {
        return Err(Error::msg(format!(
            "{} has no audio.",
            crate::error::file_name(source)
        )));
    }
    let size = format!(
        "{}x{}",
        width.clamp(64, 3840) / 2 * 2,
        height.clamp(64, 2160) / 2 * 2
    );
    let color: String = format!(
        "0x{}",
        color
            .trim_start_matches('#')
            .chars()
            .filter(char::is_ascii_hexdigit)
            .take(6)
            .collect::<String>()
    );
    let visual = match style {
        Visual::Wave => format!("showwaves=s={size}:mode=cline:rate=30:colors={color}"),
        Visual::Bars => {
            format!("showfreqs=s={size}:mode=bar:ascale=sqrt:fscale=log:colors={color}")
        }
        Visual::Spectrum => {
            format!("showspectrum=s={size}:mode=combined:color=fire:slide=scroll:scale=cbrt")
        }
    };
    let args = vec![
        "-i".into(),
        p(source),
        "-filter_complex".into(),
        format!("[0:a:0]{visual},format=yuv420p[v]"),
        "-map".into(),
        "[v]".into(),
        "-map".into(),
        "0:a:0".into(),
        "-c:v".into(),
        "libx264".into(),
        "-preset".into(),
        "medium".into(),
        "-crf".into(),
        "22".into(),
        "-r".into(),
        "30".into(),
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        "192k".into(),
        "-shortest".into(),
        "-movflags".into(),
        "+faststart".into(),
        p(output),
    ];
    ffmpeg(args, pr.duration, ctx).await
}

// MARK: Any-file helpers

pub async fn compress(
    source: &Path,
    squeeze: Squeeze,
    max_height: Option<u32>,
    output: &Path,
    ctx: &Ctx,
) -> Result<()> {
    let pr = probe(source, ctx).await?;
    let format = output_format(output, Format::Mp4);
    let mut args = vec!["-i".into(), p(source)];
    if pr.has_video && format.family() == Family::Movie {
        let scale = max_height
            .map(|h| format!("scale=-2:'min({h},ih)'"))
            .unwrap_or_else(|| EVEN.into());
        args.extend(["-vf".into(), scale]);
        args.extend(encoder_args(format, true, Some(squeeze)));
    } else {
        args.extend(["-map".into(), "0:a:0".into()]);
        args.extend(encoder_args(
            if format.family() == Family::Sound {
                format
            } else {
                Format::M4a
            },
            false,
            Some(squeeze),
        ));
    }
    args.push(p(output));
    ffmpeg(args, pr.duration, ctx).await
}

/// Rewrites container tags without re-encoding. `strip` removes everything first.
pub async fn rewrite_tags(
    source: &Path,
    tags: &BTreeMap<String, String>,
    strip: bool,
    output: &Path,
    ctx: &Ctx,
) -> Result<()> {
    let mut args = vec![
        "-i".into(),
        p(source),
        "-map".into(),
        "0".into(),
        "-c".into(),
        "copy".into(),
        "-map_metadata".into(),
        if strip { "-1".into() } else { "0".into() },
    ];
    for (k, v) in tags {
        args.extend(["-metadata".into(), format!("{k}={v}")]);
    }
    args.push(p(output));
    ffmpeg(args, 0.0, ctx).await
}

/// One frame as PNG bytes, for previews in the tool panels.
pub async fn still_frame(source: &Path, at: f64, max_width: u32, ctx: &Ctx) -> Result<Vec<u8>> {
    let dir = tempfile::tempdir()?;
    let png = dir.path().join("still.png");
    let args = vec![
        "-ss".into(),
        secs(at),
        "-i".into(),
        p(source),
        "-frames:v".into(),
        "1".into(),
        "-vf".into(),
        format!("scale='min({max_width},iw)':-2"),
        p(&png),
    ];
    ffmpeg(args, 0.0, ctx).await?;
    Ok(std::fs::read(&png)?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn missing_encoders_fall_back_to_built_in_ones() {
        let have: std::collections::HashSet<String> = ["vorbis", "opus", "aac"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let mut args: Vec<String> = ["-i", "in.wav", "-c:a", "libvorbis", "-q:a", "5", "out.ogg"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        super::adapt_encoders(&mut args, &have);
        assert_eq!(args[3], "vorbis");
        assert_eq!(&args[4..8], ["-strict", "-2", "-ac", "2"]);
        assert_eq!(args.last().unwrap(), "out.ogg");
        // Encoders the build has, and unknown builds, are left alone.
        let mut aac: Vec<String> = ["-c:a", "aac", "o.m4a"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        super::adapt_encoders(&mut aac, &have);
        assert_eq!(aac, ["-c:a", "aac", "o.m4a"]);
        let mut x: Vec<String> = ["-c:a", "libopus", "o.opus"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        super::adapt_encoders(&mut x, &Default::default());
        assert_eq!(x[1], "libopus");
    }

    use super::*;

    #[test]
    fn clocks() {
        assert_eq!(parse_clock("1:15.5"), Some(75.5));
        assert_eq!(parse_clock("0:01:15"), Some(75.0));
        assert_eq!(parse_clock("x"), None);
        assert_eq!(clock(75.5), "1:15.5");
    }

    #[test]
    fn tempo_chains_stay_in_range() {
        assert_eq!(atempo_chain(4.0), "atempo=2.0,atempo=2");
        assert_eq!(atempo_chain(0.25), "atempo=0.5,atempo=0.5");
    }

    #[test]
    fn audio_only_args_drop_faststart() {
        assert!(!encoder_args(Format::Mp4, false, None).contains(&"-movflags".to_string()));
        assert_eq!(
            encoder_args(Format::Mp3, false, Some(Squeeze::Strong)),
            vec!["-vn", "-c:a", "libmp3lame", "-b:a", "80k"]
        );
    }
}
