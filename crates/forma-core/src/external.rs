//! Optional helper programs and an async process runner that honours cancellation.

use crate::Ctx;
use crate::error::{Error, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;

/// GUI apps don't inherit the shell PATH, so look in the usual install places too.
const FOLDERS: &[&str] = &[
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/opt/local/bin",
    "/usr/bin",
    "/snap/bin",
];

pub fn find(name: &str, preferred: Option<&Path>) -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    if let Some(p) = preferred {
        // An explicit FFmpeg path also locates its sibling ffprobe.
        let candidate = if p.file_stem().is_some_and(|s| s == name) {
            p.to_path_buf()
        } else {
            p.with_file_name(&exe)
        };
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    dirs.extend(FOLDERS.iter().map(PathBuf::from));
    dirs.into_iter().map(|d| d.join(&exe)).find(|p| p.is_file())
}

pub fn ffmpeg(ctx: &Ctx) -> Result<PathBuf> {
    find("ffmpeg", ctx.settings.ffmpeg_path.as_deref()).ok_or(Error::NeedsFfmpeg)
}

pub fn ffprobe(ctx: &Ctx) -> Option<PathBuf> {
    find("ffprobe", ctx.settings.ffmpeg_path.as_deref())
}

pub struct Outcome {
    pub stdout: Vec<u8>,
    pub stderr_tail: String,
}

/// Runs a program to completion. Each stdout line goes to `on_line` when given (otherwise stdout is
/// collected). Cancelling the context kills the process.
pub async fn run(
    program: &Path,
    args: &[String],
    ctx: &Ctx,
    mut on_line: Option<&mut (dyn FnMut(&str) + Send)>,
) -> Result<Outcome> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| {
            Error::msg(format!(
                "Couldn't start {}: {e}",
                crate::error::file_name(program)
            ))
        })?;

    let mut stdout = child.stdout.take().expect("piped");
    let mut stderr = child.stderr.take().expect("piped");
    let err_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf).await;
        let text = String::from_utf8_lossy(&buf).into_owned();
        let start = text.len().saturating_sub(2000);
        text[text.floor_char_boundary(start)..].to_string()
    });

    let mut collected = Vec::new();
    let read = async {
        if let Some(f) = on_line.as_mut() {
            let mut lines = BufReader::new(&mut stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                f(&line);
            }
        } else {
            let _ = stdout.read_to_end(&mut collected).await;
        }
    };

    tokio::select! {
        _ = ctx.cancel.cancelled() => {
            let _ = child.kill().await;
            return Err(Error::Cancelled);
        }
        _ = read => {}
    }
    let status = tokio::select! {
        _ = ctx.cancel.cancelled() => { let _ = child.kill().await; return Err(Error::Cancelled); }
        s = child.wait() => s?,
    };
    let stderr_tail = err_task.await.unwrap_or_default();
    if !status.success() {
        let last = stderr_tail
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        let name = crate::error::file_name(program);
        return Err(Error::msg(if last.is_empty() {
            format!("{name} stopped ({status}).")
        } else {
            format!("{name}: {last}")
        }));
    }
    Ok(Outcome {
        stdout: collected,
        stderr_tail,
    })
}

/// Runs a short blocking job off the async runtime.
pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| Error::msg(format!("Worker stopped: {e}")))?
}
