//! Documents go through one small model so every reader works with every writer:
//! Markdown, HTML, Word, RTF, plain text and PDF (text layer).

use crate::Format;
use crate::error::{Error, Result};
use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: Option<String>,
}

impl Span {
    pub fn plain(text: impl Into<String>) -> Self {
        Span {
            text: text.into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(u8, Vec<Span>),
    Paragraph(Vec<Span>),
    /// `Some(n)` numbered, `None` bulleted.
    Item(Option<u32>, Vec<Span>),
    Quote(Vec<Span>),
    Code(String),
    Rule,
    PageBreak,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Doc {
    pub blocks: Vec<Block>,
}

fn plain_text(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

impl Doc {
    pub fn plain_text(&self) -> String {
        let mut out = Vec::new();
        for b in &self.blocks {
            out.push(match b {
                Block::Heading(_, s) | Block::Paragraph(s) | Block::Quote(s) => plain_text(s),
                Block::Item(Some(n), s) => format!("{n}. {}", plain_text(s)),
                Block::Item(None, s) => format!("• {}", plain_text(s)),
                Block::Code(c) => c.clone(),
                Block::Rule => "———".into(),
                Block::PageBreak => "\u{000C}".into(),
            });
        }
        out.join("\n\n") + "\n"
    }

    /// Plain text: blank lines separate paragraphs; single newlines are kept as line breaks.
    pub fn from_plain(text: &str) -> Doc {
        let text = text.replace("\r\n", "\n");
        let blocks = text
            .split("\n\n")
            .filter(|p| !p.trim().is_empty())
            .map(|p| {
                if p.contains('\u{000C}') && p.trim() == "\u{000C}" {
                    Block::PageBreak
                } else {
                    Block::Code(p.trim_end().to_string())
                }
            })
            .collect();
        Doc { blocks }
    }
}

pub fn read_text(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).map_err(|_| Error::unreadable(path))?;
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        let le = bytes[0] == 0xFF;
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| {
                if le {
                    u16::from_le_bytes(c)
                } else {
                    u16::from_be_bytes(c)
                }
            })
            .collect();
        return Ok(String::from_utf16_lossy(&units));
    }
    let text = String::from_utf8_lossy(&bytes);
    Ok(text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_string())
}

// MARK: Readers

pub fn read(path: &Path, format: Format) -> Result<Doc> {
    match format {
        Format::Txt => Ok(Doc::from_plain(&read_text(path)?)),
        Format::Md => Ok(from_markdown(&read_text(path)?)),
        Format::Html => Ok(from_html(&read_text(path)?)),
        Format::Docx => from_docx(path),
        Format::Rtf => Ok(from_rtf(&read_text(path)?)),
        Format::Pdf => {
            let pages = crate::pdf::page_texts(path)?;
            let mut blocks = Vec::new();
            for (i, page) in pages.iter().enumerate() {
                if i > 0 {
                    blocks.push(Block::PageBreak);
                }
                for para in page.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
                    blocks.push(Block::Paragraph(vec![Span::plain(para.replace('\n', " "))]));
                }
            }
            Ok(Doc { blocks })
        }
        _ => Err(Error::msg(format!(
            "{} isn't a document format.",
            format.label()
        ))),
    }
}

pub fn from_markdown(source: &str) -> Doc {
    use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
    let mut doc = Doc::default();
    let mut spans: Vec<Span> = Vec::new();
    let (mut bold, mut italic) = (0, 0);
    let mut link: Option<String> = None;
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut heading: Option<u8> = None;
    let mut quote = 0;
    let mut code: Option<String> = None;
    let push_span = |spans: &mut Vec<Span>,
                     text: &str,
                     bold: i32,
                     italic: i32,
                     code: bool,
                     link: &Option<String>| {
        spans.push(Span {
            text: text.to_string(),
            bold: bold > 0,
            italic: italic > 0,
            code,
            link: link.clone(),
        });
    };

    let finish = |doc: &mut Doc,
                  spans: &mut Vec<Span>,
                  heading: Option<u8>,
                  lists: &mut Vec<Option<u64>>,
                  quote: i32| {
        if spans.iter().all(|s| s.text.trim().is_empty()) {
            spans.clear();
            return;
        }
        let content = std::mem::take(spans);
        let block = if let Some(level) = heading {
            Block::Heading(level, content)
        } else if let Some(kind) = lists.last_mut() {
            let n = kind.map(|n| n as u32);
            if let Some(n) = kind.as_mut() {
                *n += 1;
            }
            Block::Item(n, content)
        } else if quote > 0 {
            Block::Quote(content)
        } else {
            Block::Paragraph(content)
        };
        doc.blocks.push(block);
    };

    for event in Parser::new_ext(
        source,
        Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES,
    ) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                });
            }
            Event::End(TagEnd::Heading(_)) => {
                finish(&mut doc, &mut spans, heading, &mut lists, quote);
                heading = None;
            }
            Event::Start(Tag::List(start)) => lists.push(start),
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::End(TagEnd::Item)
            | Event::End(TagEnd::Paragraph)
            | Event::End(TagEnd::TableRow)
            | Event::End(TagEnd::TableHead) => {
                finish(&mut doc, &mut spans, heading, &mut lists, quote)
            }
            Event::End(TagEnd::TableCell) => spans.push(Span::plain("  ")),
            Event::Start(Tag::BlockQuote(_)) => quote += 1,
            Event::End(TagEnd::BlockQuote(_)) => quote -= 1,
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold -= 1,
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic -= 1,
            Event::Start(Tag::Link { dest_url, .. }) => link = Some(dest_url.to_string()),
            Event::End(TagEnd::Link) => link = None,
            Event::Start(Tag::CodeBlock(_)) => code = Some(String::new()),
            Event::End(TagEnd::CodeBlock) => {
                if let Some(c) = code.take() {
                    doc.blocks
                        .push(Block::Code(c.trim_end_matches('\n').to_string()));
                }
            }
            Event::Text(t) => match code.as_mut() {
                Some(c) => c.push_str(&t),
                None => push_span(&mut spans, &t, bold, italic, false, &link),
            },
            Event::Code(t) => push_span(&mut spans, &t, bold, italic, true, &link),
            Event::SoftBreak => push_span(&mut spans, " ", bold, italic, false, &link),
            Event::HardBreak => push_span(&mut spans, "\n", bold, italic, false, &link),
            Event::Rule => doc.blocks.push(Block::Rule),
            Event::Html(h) | Event::InlineHtml(h) if h.contains("page-break") => {
                doc.blocks.push(Block::PageBreak);
            }
            _ => {}
        }
    }
    finish(&mut doc, &mut spans, heading, &mut lists, quote);
    doc
}

pub fn from_html(html: &str) -> Doc {
    // htmd turns HTML into Markdown (dropping scripts and styles); Markdown then gives structure.
    // Nothing is fetched: images and other remote resources are ignored.
    let converter = htmd::HtmlToMarkdown::builder()
        .skip_tags(vec!["script", "style", "head", "img", "iframe", "svg"])
        .build();
    let md = converter.convert(html).unwrap_or_else(|_| html.to_string());
    from_markdown(&md)
}

pub fn from_docx(path: &Path) -> Result<Doc> {
    use quick_xml::events::Event;
    let file = std::fs::File::open(path).map_err(|_| Error::unreadable(path))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| {
        Error::msg(format!(
            "{} isn't a valid Word document.",
            crate::error::file_name(path)
        ))
    })?;
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .map_err(|_| Error::msg("The Word document has no body."))?
        .take(64 << 20)
        .read_to_string(&mut xml)?;

    let mut reader = quick_xml::Reader::from_str(&xml);
    let mut doc = Doc::default();
    let mut spans: Vec<Span> = Vec::new();
    let (mut style, mut numbered, mut bold, mut italic, mut in_text) =
        (String::new(), false, false, false, false);
    let mut list_counter = 0u32;
    loop {
        match reader.read_event()? {
            Event::Start(e) | Event::Empty(e) => {
                let name = e.name();
                let local = name.local_name();
                let val = || {
                    e.attributes()
                        .flatten()
                        .find(|a| a.key.local_name().as_ref() == "val")
                        .map(|a| a.value.into_owned())
                };
                match local.as_ref() {
                    "p" => {
                        spans.clear();
                        style.clear();
                        numbered = false;
                    }
                    "pStyle" => style = val().unwrap_or_default(),
                    "numPr" => numbered = true,
                    "r" => {
                        bold = false;
                        italic = false;
                    }
                    "b" => bold = val().is_none_or(|v| v != "0" && v != "false"),
                    "i" => italic = val().is_none_or(|v| v != "0" && v != "false"),
                    "t" => in_text = true,
                    "tab" => spans.push(Span::plain("\t")),
                    "br" => {
                        if e.attributes()
                            .flatten()
                            .any(|a| a.key.local_name().as_ref() == "type" && a.value == "page")
                        {
                            doc.blocks.push(Block::PageBreak);
                        } else {
                            spans.push(Span::plain("\n"));
                        }
                    }
                    _ => {}
                }
            }
            Event::Text(t) if in_text => {
                let text = t.xml10_content().into_owned();
                spans.push(Span {
                    text,
                    bold,
                    italic,
                    ..Default::default()
                });
            }
            Event::GeneralRef(r) if in_text => {
                let name: &str = r.as_ref();
                let ch = match name {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "apos" => "'",
                    _ => "",
                };
                spans.push(Span {
                    text: ch.to_string(),
                    bold,
                    italic,
                    ..Default::default()
                });
            }
            Event::End(e) => match e.name().local_name().as_ref() {
                "t" => in_text = false,
                "p" => {
                    let content = std::mem::take(&mut spans);
                    if content.iter().all(|s| s.text.trim().is_empty()) {
                        continue;
                    }
                    let lower = style.to_ascii_lowercase();
                    let block = if lower == "title" {
                        Block::Heading(1, content)
                    } else if let Some(level) = lower
                        .strip_prefix("heading")
                        .and_then(|n| n.parse::<u8>().ok())
                    {
                        Block::Heading(level.clamp(1, 6), content)
                    } else if numbered || lower.contains("list") {
                        list_counter += 1;
                        Block::Item(None, content)
                    } else if lower.contains("quote") {
                        Block::Quote(content)
                    } else {
                        Block::Paragraph(content)
                    };
                    doc.blocks.push(block);
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    let _ = list_counter;
    Ok(doc)
}

/// A forgiving RTF reader: text, paragraphs, bold/italic and escapes. Embedded objects are skipped.
pub fn from_rtf(rtf: &str) -> Doc {
    let bytes = rtf.as_bytes();
    let mut doc = Doc::default();
    let mut spans: Vec<Span> = Vec::new();
    let mut text = String::new();
    // (bold, italic, skip) per group
    let mut stack: Vec<(bool, bool, bool)> = vec![(false, false, false)];
    let mut skip_chars = 0usize;
    let mut i = 0;

    let flush = |text: &mut String, spans: &mut Vec<Span>, state: (bool, bool, bool)| {
        if !text.is_empty() {
            spans.push(Span {
                text: std::mem::take(text),
                bold: state.0,
                italic: state.1,
                ..Default::default()
            });
        }
    };
    let end_para = |spans: &mut Vec<Span>, doc: &mut Doc| {
        let content = std::mem::take(spans);
        if !content.iter().all(|s| s.text.trim().is_empty()) {
            doc.blocks.push(Block::Paragraph(content));
        }
    };

    while i < bytes.len() {
        let state = *stack.last().unwrap();
        match bytes[i] {
            b'{' => {
                flush(&mut text, &mut spans, state);
                stack.push(state);
                // Destinations we never render.
                let rest = &rtf[i + 1..];
                let skip = [
                    "\\*",
                    "\\fonttbl",
                    "\\colortbl",
                    "\\stylesheet",
                    "\\info",
                    "\\pict",
                    "\\object",
                    "\\header",
                    "\\footer",
                    "\\listtable",
                    "\\listoverridetable",
                ]
                .iter()
                .any(|d| rest.starts_with(d));
                if skip {
                    stack.last_mut().unwrap().2 = true;
                }
                i += 1;
            }
            b'}' => {
                flush(&mut text, &mut spans, state);
                if stack.len() > 1 {
                    stack.pop();
                }
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= bytes.len() {
                    break;
                }
                let c = bytes[i];
                if c == b'\'' && i + 2 < bytes.len() {
                    if let Ok(v) = u8::from_str_radix(&rtf[i + 1..i + 3], 16) {
                        if !state.2 && skip_chars == 0 {
                            text.push(cp1252(v));
                        }
                        skip_chars = skip_chars.saturating_sub(1);
                    }
                    i += 3;
                    continue;
                }
                if !c.is_ascii_alphabetic() {
                    if !state.2 {
                        match c {
                            b'\\' | b'{' | b'}' => text.push(c as char),
                            b'~' => text.push('\u{00A0}'),
                            _ => {}
                        }
                    }
                    i += 1;
                    continue;
                }
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let word = &rtf[start..i];
                let num_start = i;
                if i < bytes.len() && (bytes[i] == b'-' || bytes[i].is_ascii_digit()) {
                    i += 1;
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let param: Option<i32> = rtf[num_start..i].parse().ok();
                if i < bytes.len() && bytes[i] == b' ' {
                    i += 1;
                }
                if state.2 {
                    continue;
                }
                match word {
                    "par" | "sect" => {
                        flush(&mut text, &mut spans, state);
                        end_para(&mut spans, &mut doc);
                    }
                    "page" => {
                        flush(&mut text, &mut spans, state);
                        end_para(&mut spans, &mut doc);
                        doc.blocks.push(Block::PageBreak);
                    }
                    "line" => text.push('\n'),
                    "tab" => text.push('\t'),
                    "b" => {
                        flush(&mut text, &mut spans, state);
                        stack.last_mut().unwrap().0 = param != Some(0);
                    }
                    "i" => {
                        flush(&mut text, &mut spans, state);
                        stack.last_mut().unwrap().1 = param != Some(0);
                    }
                    "plain" => {
                        flush(&mut text, &mut spans, state);
                        let s = stack.last_mut().unwrap();
                        s.0 = false;
                        s.1 = false;
                    }
                    "u" => {
                        if let Some(p) = param {
                            let code = if p < 0 { (p + 65536) as u32 } else { p as u32 };
                            if let Some(ch) = char::from_u32(code) {
                                text.push(ch);
                            }
                            skip_chars = 1;
                        }
                    }
                    "emdash" => text.push('—'),
                    "endash" => text.push('–'),
                    "bullet" => text.push('•'),
                    "lquote" => text.push('‘'),
                    "rquote" => text.push('’'),
                    "ldblquote" => text.push('“'),
                    "rdblquote" => text.push('”'),
                    _ => {}
                }
            }
            b'\r' | b'\n' => i += 1,
            _ => {
                let ch_len = rtf[i..].chars().next().map(char::len_utf8).unwrap_or(1);
                if !state.2 {
                    if skip_chars > 0 {
                        skip_chars -= 1;
                    } else {
                        text.push_str(&rtf[i..i + ch_len]);
                    }
                }
                i += ch_len;
            }
        }
    }
    flush(&mut text, &mut spans, *stack.last().unwrap());
    end_para(&mut spans, &mut doc);
    doc
}

fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];
    if (0x80..0xA0).contains(&b) {
        HIGH[(b - 0x80) as usize]
    } else {
        b as char
    }
}

// MARK: Writers

pub fn write(doc: &Doc, format: Format, output: &Path) -> Result<()> {
    match format {
        Format::Txt => std::fs::write(output, doc.plain_text())?,
        Format::Md => std::fs::write(output, to_markdown(doc))?,
        Format::Html => std::fs::write(output, to_html(doc, &title_of(doc)))?,
        Format::Rtf => std::fs::write(output, to_rtf(doc))?,
        Format::Docx => to_docx(doc, output)?,
        Format::Pdf => crate::pdf::write_document(doc, output)?,
        _ => {
            return Err(Error::msg(format!(
                "Can't write a document as {}.",
                format.label()
            )));
        }
    }
    Ok(())
}

fn title_of(doc: &Doc) -> String {
    doc.blocks
        .iter()
        .find_map(|b| {
            if let Block::Heading(_, s) = b {
                Some(plain_text(s))
            } else {
                None
            }
        })
        .unwrap_or_else(|| "Document".into())
}

fn md_spans(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|s| {
            if s.text.trim().is_empty() {
                return s.text.clone();
            }
            let lead = &s.text[..s.text.len() - s.text.trim_start().len()];
            let trail = &s.text[s.text.trim_end().len()..];
            let mut t = s.text.trim().to_string();
            if s.code {
                t = format!("`{t}`");
            }
            if s.italic {
                t = format!("*{t}*");
            }
            if s.bold {
                t = format!("**{t}**");
            }
            if let Some(l) = &s.link {
                t = format!("[{t}]({l})");
            }
            format!("{lead}{t}{trail}")
        })
        .collect()
}

pub fn to_markdown(doc: &Doc) -> String {
    let mut out: Vec<String> = Vec::new();
    for b in &doc.blocks {
        out.push(match b {
            Block::Heading(l, s) => format!("{} {}", "#".repeat(*l as usize), md_spans(s)),
            Block::Paragraph(s) => md_spans(s),
            Block::Item(Some(n), s) => format!("{n}. {}", md_spans(s)),
            Block::Item(None, s) => format!("- {}", md_spans(s)),
            Block::Quote(s) => format!("> {}", md_spans(s)),
            Block::Code(c) => format!("```\n{c}\n```"),
            Block::Rule => "---".into(),
            Block::PageBreak => "<div style=\"page-break-after: always\"></div>".into(),
        });
    }
    out.join("\n\n") + "\n"
}

fn html_spans(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|s| {
            let mut t = html_escape::encode_text(&s.text).replace('\n', "<br>");
            if s.code {
                t = format!("<code>{t}</code>");
            }
            if s.italic {
                t = format!("<em>{t}</em>");
            }
            if s.bold {
                t = format!("<strong>{t}</strong>");
            }
            if let Some(l) = &s.link {
                t = format!(
                    "<a href=\"{}\">{t}</a>",
                    html_escape::encode_double_quoted_attribute(l)
                );
            }
            t
        })
        .collect()
}

pub fn to_html(doc: &Doc, title: &str) -> String {
    let mut body = Vec::new();
    let mut open_list: Option<&str> = None;
    for b in &doc.blocks {
        let wanted = match b {
            Block::Item(Some(_), _) => Some("ol"),
            Block::Item(None, _) => Some("ul"),
            _ => None,
        };
        if open_list != wanted {
            if let Some(tag) = open_list {
                body.push(format!("</{tag}>"));
            }
            if let Some(tag) = wanted {
                body.push(format!("<{tag}>"));
            }
            open_list = wanted;
        }
        body.push(match b {
            Block::Heading(l, s) => format!("<h{l}>{}</h{l}>", html_spans(s)),
            Block::Paragraph(s) => format!("<p>{}</p>", html_spans(s)),
            Block::Item(_, s) => format!("<li>{}</li>", html_spans(s)),
            Block::Quote(s) => format!("<blockquote>{}</blockquote>", html_spans(s)),
            Block::Code(c) => format!("<pre><code>{}</code></pre>", html_escape::encode_text(c)),
            Block::Rule => "<hr>".into(),
            Block::PageBreak => "<div style=\"page-break-after: always\"></div>".into(),
        });
    }
    if let Some(tag) = open_list {
        body.push(format!("</{tag}>"));
    }
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<style>\nbody{{font:16px/1.6 -apple-system,'Segoe UI',Helvetica,Arial,sans-serif;max-width:46rem;margin:3rem auto;padding:0 1.25rem;color:#1d1d24}}\npre,code{{font-family:ui-monospace,Menlo,Consolas,monospace;font-size:.9em}}\npre{{background:#f4f4f8;padding:1rem;border-radius:8px;overflow:auto}}\nblockquote{{border-left:3px solid #5b5bff;margin-left:0;padding-left:1rem;color:#555}}\na{{color:#4b45f2}}\n</style>\n</head>\n<body>\n{}\n</body>\n</html>\n",
        html_escape::encode_text(title),
        body.join("\n")
    )
}

fn rtf_escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\n' => out.push_str("\\line "),
            '\t' => out.push_str("\\tab "),
            c if (c as u32) < 128 => out.push(c),
            c => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{}?", *unit as i16));
                }
            }
        }
    }
    out
}

pub fn to_rtf(doc: &Doc) -> String {
    let runs = |spans: &[Span]| -> String {
        spans
            .iter()
            .map(|s| {
                let mut open = String::new();
                if s.bold {
                    open.push_str("\\b");
                }
                if s.italic {
                    open.push_str("\\i");
                }
                if s.code {
                    open.push_str("\\f1");
                }
                if open.is_empty() {
                    rtf_escape(&s.text)
                } else {
                    format!("{{{open} {}}}", rtf_escape(&s.text))
                }
            })
            .collect()
    };
    let mut out = String::from(
        "{\\rtf1\\ansi\\ansicpg1252\\deff0{\\fonttbl{\\f0\\fswiss Helvetica;}{\\f1\\fmodern Courier New;}}\n\\f0\\fs24\n",
    );
    for b in &doc.blocks {
        let para = match b {
            Block::Heading(l, s) => format!(
                "{{\\pard\\sb240\\sa120\\b\\fs{} {}\\par}}",
                [44, 36, 30, 26, 24, 24][(*l as usize - 1).min(5)],
                runs(s)
            ),
            Block::Paragraph(s) => format!("{{\\pard\\sa160 {}\\par}}", runs(s)),
            Block::Item(Some(n), s) => {
                format!("{{\\pard\\li360\\fi-240\\sa80 {n}.\\tab {}\\par}}", runs(s))
            }
            Block::Item(None, s) => format!(
                "{{\\pard\\li360\\fi-240\\sa80 \\bullet\\tab {}\\par}}",
                runs(s)
            ),
            Block::Quote(s) => format!("{{\\pard\\li480\\sa160\\i {}\\par}}", runs(s)),
            Block::Code(c) => format!("{{\\pard\\sa160\\f1\\fs20 {}\\par}}", rtf_escape(c)),
            Block::Rule => "{\\pard\\brdrb\\brdrs\\brdrw10\\sa160 \\par}".into(),
            Block::PageBreak => "\\page".into(),
        };
        out.push_str(&para);
        out.push('\n');
    }
    out.push('}');
    out
}

pub fn to_docx(doc: &Doc, output: &Path) -> Result<()> {
    use docx_rs::{BreakType, Docx, Paragraph, Run, RunFonts};
    let runs = |spans: &[Span], size: Option<usize>, force_bold: bool| -> Vec<Run> {
        spans
            .iter()
            .map(|s| {
                let mut r = Run::new();
                for (i, line) in s.text.split('\n').enumerate() {
                    if i > 0 {
                        r = r.add_break(BreakType::TextWrapping);
                    }
                    r = r.add_text(line);
                }
                if s.bold || force_bold {
                    r = r.bold();
                }
                if s.italic {
                    r = r.italic();
                }
                if s.code {
                    r = r.fonts(RunFonts::new().ascii("Courier New").hi_ansi("Courier New"));
                }
                if let Some(sz) = size {
                    r = r.size(sz);
                }
                r
            })
            .collect()
    };
    let mut docx = Docx::new();
    for b in &doc.blocks {
        let p = match b {
            Block::Heading(l, s) => {
                let size = [40, 32, 28, 26, 24, 24][(*l as usize - 1).min(5)];
                runs(s, Some(size), true)
                    .into_iter()
                    .fold(Paragraph::new().style(&format!("Heading{l}")), |p, r| {
                        p.add_run(r)
                    })
            }
            Block::Paragraph(s) => runs(s, None, false)
                .into_iter()
                .fold(Paragraph::new(), |p, r| p.add_run(r)),
            Block::Item(n, s) => {
                let marker = n.map(|n| format!("{n}.\t")).unwrap_or_else(|| "•\t".into());
                runs(s, None, false).into_iter().fold(
                    Paragraph::new()
                        .add_run(Run::new().add_text(marker))
                        .indent(Some(360), None, None, None),
                    |p, r| p.add_run(r),
                )
            }
            Block::Quote(s) => runs(s, None, false).into_iter().fold(
                Paragraph::new().indent(Some(720), None, None, None),
                |p, r| p.add_run(r.italic()),
            ),
            Block::Code(c) => {
                let mut r = Run::new()
                    .fonts(RunFonts::new().ascii("Courier New").hi_ansi("Courier New"))
                    .size(20);
                for (i, line) in c.split('\n').enumerate() {
                    if i > 0 {
                        r = r.add_break(BreakType::TextWrapping);
                    }
                    r = r.add_text(line);
                }
                Paragraph::new().add_run(r)
            }
            Block::Rule => Paragraph::new().add_run(Run::new().add_text("———")),
            Block::PageBreak => Paragraph::new().add_run(Run::new().add_break(BreakType::Page)),
        };
        docx = docx.add_paragraph(p);
    }
    let file = std::fs::File::create(output)?;
    docx.build()
        .pack(file)
        .map_err(|e| Error::msg(format!("Couldn't write the Word file: {e}")))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Doc {
        from_markdown(
            "# Title\n\nSome **bold** and *italic* with [a link](https://example.com) and `code`.\n\n- one\n- two\n\n1. first\n2. second\n\n> quoted\n\n```\nlet x = 1;\n```\n\n---\n\nCafé ünïcode — “quotes”.\n",
        )
    }

    #[test]
    fn markdown_structure() {
        let d = sample();
        assert!(matches!(&d.blocks[0], Block::Heading(1, s) if plain_text(s) == "Title"));
        let Block::Paragraph(spans) = &d.blocks[1] else {
            panic!()
        };
        assert!(spans.iter().any(|s| s.bold && s.text == "bold"));
        assert!(
            spans
                .iter()
                .any(|s| s.link.as_deref() == Some("https://example.com"))
        );
        assert!(
            d.blocks
                .contains(&Block::Item(Some(2), vec![Span::plain("second")]))
        );
        assert!(d.blocks.contains(&Block::Code("let x = 1;".into())));
    }

    #[test]
    fn markdown_round_trip_keeps_blocks() {
        let d = sample();
        assert_eq!(from_markdown(&to_markdown(&d)).blocks.len(), d.blocks.len());
    }

    #[test]
    fn html_round_trip_keeps_headings_and_emphasis() {
        let d = from_html(&to_html(&sample(), "t"));
        assert!(matches!(&d.blocks[0], Block::Heading(1, _)));
        assert!(d.plain_text().contains("Café ünïcode"));
    }

    #[test]
    fn rtf_round_trip_keeps_text_and_bold() {
        let d = from_rtf(&to_rtf(&sample()));
        let text = d.plain_text();
        assert!(
            text.contains("Title") && text.contains("Café ünïcode — “quotes”"),
            "{text}"
        );
        assert!(d.blocks.iter().any(|b| matches!(b, Block::Paragraph(s) if s.iter().any(|x| x.bold && x.text.contains("bold")))));
    }

    #[test]
    fn docx_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.docx");
        to_docx(&sample(), &path).unwrap();
        let back = from_docx(&path).unwrap();
        assert!(
            matches!(&back.blocks[0], Block::Heading(1, _)),
            "{:?}",
            back.blocks[0]
        );
        assert!(back.plain_text().contains("Café ünïcode"));
        assert!(
            back.blocks
                .iter()
                .any(|b| matches!(b, Block::Paragraph(s) if s.iter().any(|x| x.bold)))
        );
    }
}
