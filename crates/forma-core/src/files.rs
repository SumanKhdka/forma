//! Output naming, checksums and archives.

use crate::error::{Error, Result};
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Paths handed out but maybe not written yet, so parallel jobs never pick the same name.
static CLAIMED: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

pub fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into())
}

/// `folder/base suffix.ext`, adding " 2", " 3"… until the name is free. Never overwrites.
pub fn claim(folder: &Path, base: &str, suffix: &str, ext: &str) -> PathBuf {
    let stem = if suffix.is_empty() {
        base.to_string()
    } else {
        format!("{base} {suffix}")
    };
    let mut claimed = CLAIMED.lock();
    for n in 1.. {
        let name = if n == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} {n}.{ext}")
        };
        let candidate = folder.join(name);
        if !candidate.exists() && !claimed.contains(&candidate) {
            claimed.insert(candidate.clone());
            return candidate;
        }
    }
    unreachable!()
}

pub fn claim_folder(parent: &Path, name: &str) -> Result<PathBuf> {
    let mut claimed = CLAIMED.lock();
    for n in 1.. {
        let candidate = parent.join(if n == 1 {
            name.to_string()
        } else {
            format!("{name} {n}")
        });
        if !candidate.exists() && !claimed.contains(&candidate) {
            std::fs::create_dir_all(&candidate)?;
            claimed.insert(candidate.clone());
            return Ok(candidate);
        }
    }
    unreachable!()
}

pub fn size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

pub fn sha256(path: &Path, ctx: &crate::Ctx, done: &mut u64, total: u64) -> Result<String> {
    let mut reader = BufReader::with_capacity(
        1 << 20,
        File::open(path).map_err(|_| Error::unreadable(path))?,
    );
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 4 << 20];
    loop {
        ctx.check()?;
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        *done += n as u64;
        if total > 0 {
            ctx.progress(*done as f64 / total as f64);
        }
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// "digest  name" lines, the format `shasum -a 256 -c` accepts.
pub fn checksum_report(files: &[PathBuf], ctx: &crate::Ctx) -> Result<String> {
    let total = files.iter().map(|f| size(f)).sum();
    let mut done = 0;
    let mut lines = Vec::new();
    for f in files {
        lines.push(format!(
            "{}  {}",
            sha256(f, ctx, &mut done, total)?,
            crate::error::file_name(f)
        ));
    }
    Ok(lines.join("\n"))
}

/// Creates a ZIP of regular files (stored by name only; links and folders are skipped).
pub fn zip_files(files: &[PathBuf], output: &Path, ctx: &crate::Ctx) -> Result<PathBuf> {
    let mut zip = zip::ZipWriter::new(File::create(output)?);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut names = HashSet::new();
    for (i, f) in files.iter().enumerate() {
        ctx.check()?;
        let meta = std::fs::symlink_metadata(f)?;
        if !meta.is_file() {
            continue;
        }
        let mut name = crate::error::file_name(f);
        let mut n = 2;
        while !names.insert(name.clone()) {
            name = format!(
                "{} {n}.{}",
                stem(f),
                f.extension().and_then(|e| e.to_str()).unwrap_or("")
            );
            n += 1;
        }
        zip.start_file(name, options)?;
        let mut data = Vec::new();
        File::open(f)?.read_to_end(&mut data)?;
        zip.write_all(&data)?;
        ctx.progress((i + 1) as f64 / files.len() as f64);
    }
    zip.finish()?;
    Ok(output.to_path_buf())
}

/// Copies each file to "name copy.ext" beside it.
pub fn duplicate(file: &Path) -> Result<PathBuf> {
    let folder = file.parent().unwrap_or(Path::new("."));
    let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("");
    let target = claim(folder, &stem(file), "copy", ext);
    std::fs::copy(file, &target)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claims_never_collide() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.png"), b"x").unwrap();
        let first = claim(dir.path(), "a", "", "png");
        let second = claim(dir.path(), "a", "", "png");
        assert_eq!(first.file_name().unwrap(), "a 2.png");
        assert_eq!(second.file_name().unwrap(), "a 3.png");
    }

    #[test]
    fn sha256_matches_known_digest() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("abc.txt");
        std::fs::write(&f, b"abc").unwrap();
        let report = checksum_report(&[f], &crate::Ctx::quiet()).unwrap();
        assert!(report.starts_with(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  abc.txt"
        ));
    }
}
