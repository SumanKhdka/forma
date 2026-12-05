//! SubRip (.srt) and WebVTT (.vtt) subtitles.

use crate::Format;
use crate::error::{Error, Result};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// Reads SRT and VTT alike: any block with a "-->" line is a cue.
pub fn parse(raw: &str) -> Vec<Cue> {
    let text = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut cues = Vec::new();
    for block in text.split("\n\n") {
        let lines: Vec<&str> = block.lines().collect();
        let Some(t) = lines.iter().position(|l| l.contains("-->")) else {
            continue;
        };
        let mut sides = lines[t].split("-->");
        let (Some(a), Some(b)) = (sides.next(), sides.next()) else {
            continue;
        };
        let b = b.split_whitespace().next().unwrap_or("");
        let (Some(start), Some(end)) = (stamp(a), stamp(b)) else {
            continue;
        };
        let body: Vec<&str> = lines[t + 1..]
            .iter()
            .copied()
            .filter(|l| !l.is_empty())
            .collect();
        cues.push(Cue {
            start,
            end,
            text: body.join("\n"),
        });
    }
    cues
}

pub fn stamp(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    parts
        .iter()
        .try_fold(0.0, |acc, p| p.parse::<f64>().ok().map(|v| acc * 60.0 + v))
}

fn clock(t: f64, sep: char) -> String {
    let ms = (t * 1000.0).round() as u64;
    format!(
        "{:02}:{:02}:{:02}{sep}{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

pub fn to_srt(cues: &[Cue]) -> String {
    cues.iter()
        .enumerate()
        .map(|(i, c)| {
            format!(
                "{}\n{} --> {}\n{}\n",
                i + 1,
                clock(c.start, ','),
                clock(c.end, ','),
                c.text
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn to_vtt(cues: &[Cue]) -> String {
    let body: Vec<String> = cues
        .iter()
        .map(|c| {
            format!(
                "{} --> {}\n{}\n",
                clock(c.start, '.'),
                clock(c.end, '.'),
                c.text
            )
        })
        .collect();
    format!("WEBVTT\n\n{}", body.join("\n"))
}

pub fn convert(source: &Path, target: Format, output: &Path) -> Result<()> {
    let cues = parse(&crate::document::read_text(source)?);
    if cues.is_empty() {
        return Err(Error::msg(format!(
            "No subtitles were found in {}.",
            crate::error::file_name(source)
        )));
    }
    let body = match target {
        Format::Srt => to_srt(&cues),
        Format::Vtt => to_vtt(&cues),
        Format::Txt => {
            cues.iter()
                .map(|c| c.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
                + "\n"
        }
        _ => return Err(Error::msg("Unsupported subtitle target.")),
    };
    std::fs::write(output, body)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_between_srt_and_vtt() {
        let srt = "1\n00:00:01,000 --> 00:00:02,500\nHello\n\n2\n00:00:03,000 --> 00:00:04,000\nWorld\nagain\n";
        let cues = parse(srt);
        assert_eq!(cues.len(), 2);
        assert_eq!(parse(&to_vtt(&cues)), cues);
        assert_eq!(parse(&to_srt(&cues)), cues);
        assert_eq!(cues[1].text, "World\nagain");
    }

    #[test]
    fn accepts_short_vtt_stamps_and_settings() {
        let cues = parse("WEBVTT\n\n00:05.250 --> 00:06.000 align:start\nHi\n");
        assert_eq!(cues[0].start, 5.25);
        assert_eq!(cues[0].end, 6.0);
    }
}
