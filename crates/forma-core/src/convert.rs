//! Format conversion: picks the engine for a source → target route.

use crate::error::{Error, Result};
use crate::external::blocking;
use crate::{Ctx, Family, Format};
use std::path::{Path, PathBuf};

/// Converts `source` to `target`, returning the files written. Nothing partial is left behind on
/// failure or cancellation.
pub async fn convert(source: &Path, target: Format, ctx: &Ctx) -> Result<Vec<PathBuf>> {
    let from = Format::detect(source).ok_or_else(|| {
        Error::msg(format!(
            "{} isn't a format Forma knows.",
            crate::error::file_name(source)
        ))
    })?;
    if !from.targets().contains(&target) {
        return Err(Error::msg(format!(
            "{} can't become {}.",
            from.label(),
            target.label()
        )));
    }
    ctx.check()?;

    // PDF pages to pictures produce one file per page in a folder (a single page stays a file).
    if from == Format::Pdf && target.family() == Family::Picture {
        let pages = blocking({
            let s = source.to_path_buf();
            move || crate::pdf::page_count(&s)
        })
        .await?;
        if pages > 1 {
            let folder = ctx.output_folder(source, target.ext())?;
            let (s, c) = (source.to_path_buf(), ctx.clone());
            return blocking(move || crate::pdf::render_pages(&s, &folder, target, &c)).await;
        }
    }

    let output = ctx.output(source, "", target.ext());
    let result = run(source, from, target, &output, ctx).await;
    match result {
        Ok(()) if output.exists() => Ok(vec![output]),
        Ok(()) => Err(Error::msg("The conversion produced no file.")),
        Err(e) => {
            let _ = std::fs::remove_file(&output);
            Err(e)
        }
    }
}

async fn run(source: &Path, from: Format, target: Format, output: &Path, ctx: &Ctx) -> Result<()> {
    let (s, o, c) = (source.to_path_buf(), output.to_path_buf(), ctx.clone());
    match from.family() {
        Family::Caption => blocking(move || crate::caption::convert(&s, target, &o)).await,
        Family::Sound | Family::Movie => {
            crate::media::convert(source, from, target, output, ctx).await
        }
        Family::Picture if target.family() == Family::Movie => {
            crate::media::convert(source, from, target, output, ctx).await
        }
        Family::Picture => blocking(move || crate::picture::convert(&s, target, &o, &c)).await,
        Family::Page => blocking(move || page(&s, from, target, &o, &c)).await,
    }
}

fn page(source: &Path, from: Format, target: Format, output: &Path, ctx: &Ctx) -> Result<()> {
    if target.family() == Family::Picture {
        // Text and single-page PDFs render through a PDF.
        let pdf = if from == Format::Pdf {
            source.to_path_buf()
        } else {
            let tmp = tempfile::Builder::new()
                .suffix(".pdf")
                .tempfile()?
                .into_temp_path();
            crate::document::write(&crate::document::read(source, from)?, Format::Pdf, &tmp)?;
            tmp.keep().map_err(|e| Error::Io(e.error))?
        };
        let img = crate::pdf::render_page(&pdf, 0, 1654);
        if pdf != source {
            let _ = std::fs::remove_file(&pdf);
        }
        return crate::picture::save(&img?, output, target, &ctx.settings);
    }
    let doc = crate::document::read(source, from)?;
    ctx.check()?;
    if doc.blocks.is_empty() && from == Format::Pdf {
        return Err(Error::msg(
            "This PDF has no text layer (it may be scanned).",
        ));
    }
    crate::document::write(&doc, target, output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn documents_convert_both_ways() {
        let dir = tempfile::tempdir().unwrap();
        let md = dir.path().join("note.md");
        std::fs::write(&md, "# Hello\n\nA **bold** idea.\n").unwrap();
        let ctx = Ctx::quiet();
        for target in Format::Md.targets() {
            let out = convert(&md, target, &ctx)
                .await
                .unwrap_or_else(|e| panic!("md → {target:?}: {e}"));
            assert!(crate::files::size(&out[0]) > 0);
            // And back to text again.
            if target.targets().contains(&Format::Txt) {
                let back = convert(&out[0], Format::Txt, &ctx).await.unwrap();
                let text = std::fs::read_to_string(&back[0]).unwrap();
                assert!(
                    text.contains("Hello") && text.contains("bold"),
                    "{target:?}: {text}"
                );
            }
        }
    }

    #[tokio::test]
    async fn refuses_unknown_routes() {
        let dir = tempfile::tempdir().unwrap();
        let srt = dir.path().join("a.srt");
        std::fs::write(&srt, "1\n00:00:01,000 --> 00:00:02,000\nHi\n").unwrap();
        assert!(convert(&srt, Format::Mp4, &Ctx::quiet()).await.is_err());
        assert!(convert(&srt, Format::Vtt, &Ctx::quiet()).await.is_ok());
    }
}
