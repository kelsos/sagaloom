//! Reading an existing manuscript (Word, Markdown or plain text) into a
//! title and chapters, so a draft written elsewhere can become a book.
//!
//! Chapters start at headings: Word's heading styles, Markdown's `#` lines,
//! or, in any format, a short line that reads like one ("Chapter 3",
//! "Prologue", "IV"). When there are several heading levels, the chapters
//! are the shallowest level that appears more than once, so a Markdown file
//! with one `# Title` and many `## Chapter` lines splits at the `##`.

use std::io::{Cursor, Read};
use std::sync::LazyLock;

use regex::Regex;
use zip::ZipArchive;

use crate::{Error, Result};

/// The file types a manuscript import reads, by extension.
pub const EXTENSIONS: [&str; 4] = ["docx", "md", "markdown", "txt"];

#[derive(Debug, PartialEq)]
pub struct Manuscript {
    pub title: String,
    pub author: String,
    pub chapters: Vec<(String, String)>,
}

/// One paragraph of the source, with its heading level if it is a heading.
#[derive(Debug)]
struct Para {
    text: String,
    level: Option<u8>,
}

/// Read a manuscript, going by the file name's extension.
pub fn read(name: &str, bytes: &[u8]) -> Result<Manuscript> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s).rsplit(['/', '\\']).next().unwrap_or(name);
    let (paras, title, author) = match ext.as_str() {
        "docx" => docx(bytes)?,
        "md" | "markdown" => (markdown(&text_of(bytes)?), None, None),
        "txt" => (plain(&text_of(bytes)?), None, None),
        _ => return Err(Error::BadRequest(format!("Can't read a .{ext} file. Use .docx, .md or .txt."))),
    };
    let fallback = stem.replace(['_', '-'], " ").trim().to_string();
    let mut m = split(paras, title, &fallback);
    if m.author.is_empty() {
        m.author = author.unwrap_or_default();
    }
    if m.chapters.iter().all(|(_, text)| text.trim().is_empty()) {
        return Err(Error::BadRequest("There's no text in that file.".into()));
    }
    Ok(m)
}

fn text_of(bytes: &[u8]) -> Result<String> {
    let text = String::from_utf8_lossy(bytes);
    Ok(text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n"))
}

// ---------------------------------------------------------------- formats ----

/// Markdown: `#` lines are headings; paragraphs are blocks between blank
/// lines, their lines joined (Markdown wraps lines freely).
fn markdown(text: &str) -> Vec<Para> {
    let mut out = Vec::new();
    for block in blocks(text) {
        let first = block[0].trim_start();
        let hashes = first.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hashes) && first[hashes..].starts_with(' ') && block.len() == 1 {
            out.push(Para { text: first[hashes..].trim().trim_end_matches('#').trim().to_string(), level: Some(hashes as u8) });
        } else {
            out.push(Para { text: block.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" "), level: None });
        }
    }
    out
}

/// Plain text: paragraphs are blocks between blank lines with their wrapped
/// lines joined, or, in a file with no blank lines at all, single lines.
fn plain(text: &str) -> Vec<Para> {
    let spaced = text.lines().any(|l| l.trim().is_empty());
    if !spaced {
        return text.lines().map(|l| Para { text: l.trim().to_string(), level: None }).filter(|p| !p.text.is_empty()).collect();
    }
    blocks(text)
        .into_iter()
        .map(|b| {
            // A heading line followed directly by text keeps its own paragraph.
            Para { text: b.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" "), level: None }
        })
        .collect()
}

/// Runs of non-blank lines.
fn blocks(text: &str) -> Vec<Vec<&str>> {
    let mut out: Vec<Vec<&str>> = Vec::new();
    let mut cur = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(line);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

static PARA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<w:p[ >].*?</w:p>|<w:p/>").unwrap());
static RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<w:r[ >].*?</w:r>").unwrap());
static STYLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<w:pStyle w:val="([^"]+)""#).unwrap());
static OUTLINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<w:outlineLvl w:val="(\d)""#).unwrap());
static PIECE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<w:t(?: [^>]*)?>(.*?)</w:t>|<w:tab/>|<w:br/>|<w:t/>").unwrap());
static CORE_TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<dc:title>(.*?)</dc:title>").unwrap());
static CORE_AUTHOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<dc:creator>(.*?)</dc:creator>").unwrap());
// `<w:b/>`, `<w:b />` or `<w:b w:val="true"/>` is on; `w:val="0"` is off.
static BOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<w:b(?:\s+w:val="(?:1|true|on)")?\s*/>"#).unwrap());
static ITALIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<w:i(?:\s+w:val="(?:1|true|on)")?\s*/>"#).unwrap());

/// The most of a Word document's text that's read.
const DOCX_TEXT_LIMIT: u64 = 256 * 1024 * 1024;

/// What Word fills in as the creator when nobody set a name.
const NO_AUTHOR: [&str; 4] = ["microsoft office user", "unknown", "user", "author"];

/// Word: paragraphs from `word/document.xml`, headings from their style
/// ("Heading1", "Title") or outline level, italic and bold kept as Markdown.
/// The title is the document's own, if it has one.
fn docx(bytes: &[u8]) -> Result<(Vec<Para>, Option<String>, Option<String>)> {
    let bad = || Error::BadRequest("That isn't a Word document Sagaloom can read.".into());
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| bad())?;
    let mut xml = String::new();
    // Bounded, whatever the document claims: a novel's text is a few megabytes.
    zip.by_name("word/document.xml").map_err(|_| bad())?.take(DOCX_TEXT_LIMIT).read_to_string(&mut xml).map_err(|_| bad())?;
    let mut core = String::new();
    if let Ok(f) = zip.by_name("docProps/core.xml") {
        f.take(1 << 20).read_to_string(&mut core).ok();
    }
    let field = |re: &Regex| re.captures(&core).map(|c| unescape(&c[1]).trim().to_string()).filter(|t| !t.is_empty());
    let title = field(&CORE_TITLE);
    let author = field(&CORE_AUTHOR).filter(|a| !NO_AUTHOR.contains(&a.to_lowercase().as_str()));

    let mut out = Vec::new();
    for p in PARA.find_iter(&xml) {
        let p = p.as_str();
        let style = STYLE.captures(p).map(|c| c[1].to_lowercase()).unwrap_or_default();
        let level = if style == "title" {
            Some(0)
        } else if let Some(n) = style.strip_prefix("heading").and_then(|n| n.parse::<u8>().ok()) {
            Some(n)
        } else {
            OUTLINE.captures(p).and_then(|c| c[1].parse::<u8>().ok()).map(|n| n + 1)
        };
        // Runs as (mark, text), neighbours with the same mark merged, so a
        // word split across runs doesn't come out as `*fo**o*`.
        let mut runs: Vec<(&str, String)> = Vec::new();
        for r in RUN.find_iter(p) {
            let r = r.as_str();
            let props = r.split_once("</w:rPr>").map_or("", |(props, _)| props);
            let on = |re: &Regex| re.is_match(props);
            let mut piece = String::new();
            for c in PIECE.captures_iter(r) {
                match c.get(1) {
                    Some(t) => piece.push_str(&unescape(t.as_str())),
                    None if c[0].starts_with("<w:tab") || c[0].starts_with("<w:br") => piece.push(' '),
                    None => {}
                }
            }
            let mark = match (level.is_none() && on(&BOLD), level.is_none() && on(&ITALIC)) {
                (true, true) => "***",
                (true, false) => "**",
                (false, true) => "*",
                _ => "",
            };
            // Spaces carry no style: they join whatever is next to them.
            let mark = if piece.trim().is_empty() { runs.last().map_or("", |(m, _)| *m) } else { mark };
            match runs.last_mut() {
                Some((m, t)) if *m == mark => t.push_str(&piece),
                _ => runs.push((mark, piece)),
            }
        }
        let mut text = String::new();
        for (mark, piece) in runs {
            // Marks go inside the run's own spaces.
            let (lead, rest) = piece.split_at(piece.len() - piece.trim_start().len());
            let (core, trail) = rest.split_at(rest.trim_end().len());
            if core.is_empty() {
                text.push_str(&piece);
            } else {
                text.push_str(&format!("{lead}{mark}{core}{mark}{trail}"));
            }
        }
        let text = text.trim().to_string();
        if !text.is_empty() {
            out.push(Para { text, level });
        }
    }
    Ok((out, title, author))
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

// ------------------------------------------------------------- chapters ----

/// Numbers as a heading writes them: digits, Roman numerals or words.
const NUMBER: &str = r"(?:\d+|[IVXLC]+|[ivxlc]+|(?i:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|hundred)(?:[- ](?i:one|two|three|four|five|six|seven|eight|nine))?)";

/// A line that reads like a chapter heading even without a heading style.
static CHAPTERISH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:(?i:chapter|ch\.|part|book)\s+{NUMBER}(?:\s*[:.\-–—]\s*.+|\s+.+)?|(?i:prologue|epilogue|interlude)(?:\s*[:.\-–—]\s*.+)?|\d{{1,3}}\.?|[IVXLC]{{1,7}}\.?)$"
    ))
    .unwrap()
});

/// "Chapter 3: The Low Light" names its chapter "The Low Light"; a bare
/// "Chapter Three" keeps its words.
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^(?i:chapter|ch\.)\s+{NUMBER}\s*[:.\-–—]\s*(.+)$")).unwrap());

/// "By Anne March" before the first chapter.
static BYLINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?i:by)\s+(.{2,60})$").unwrap());

fn heading_like(p: &Para) -> bool {
    let t = p.text.trim();
    // A sentence isn't a heading, but "12." and "IV." are.
    let sentence = t.ends_with('.') && t.contains(' ');
    t.chars().count() <= 60 && !sentence && CHAPTERISH.is_match(t)
}

fn chapter_title(heading: &str) -> String {
    let h = heading.trim().trim_end_matches('.');
    NUMBERED.captures(h).map_or_else(|| h.to_string(), |c| c[1].trim().to_string())
}

fn split(paras: Vec<Para>, title: Option<String>, fallback: &str) -> Manuscript {
    // The chapter level: the shallowest heading level used more than once;
    // failing that, lines that read like chapter headings.
    let mut counts = std::collections::BTreeMap::new();
    for p in &paras {
        if let Some(l) = p.level.filter(|&l| l > 0) {
            *counts.entry(l).or_insert(0) += 1;
        }
    }
    let level = counts.iter().find(|(_, n)| **n > 1).map(|(l, _)| *l);
    let starts = |p: &Para| match level {
        Some(l) => p.level == Some(l),
        None => heading_like(p),
    };
    let mut title = title;
    let mut chapters: Vec<(String, Vec<String>)> = Vec::new();
    let mut before: Vec<String> = Vec::new();
    for p in paras {
        if starts(&p) {
            chapters.push((chapter_title(&p.text), Vec::new()));
        } else if p.level.is_some_and(|l| level.is_none_or(|c| l < c)) && chapters.is_empty() && title.is_none() {
            // A lone higher heading before the chapters is the book's title.
            title = Some(p.text);
        } else if let Some((_, body)) = chapters.last_mut() {
            body.push(p.text);
        } else {
            before.push(p.text);
        }
    }
    // Before the first chapter: a short first line is the title; a page or
    // more of text is an opening chapter of its own.
    if title.is_none() && before.first().is_some_and(|l| l.chars().count() <= 80 && !l.ends_with('.')) {
        title = Some(before.remove(0));
    }
    let mut author = String::new();
    if let Some(i) = before.iter().position(|l| BYLINE.is_match(l)) {
        author = BYLINE.captures(&before.remove(i)).map(|c| c[1].trim().to_string()).unwrap_or_default();
    }
    let words: usize = before.iter().map(|p| p.split_whitespace().count()).sum();
    if chapters.is_empty() {
        chapters.push(("Chapter 1".into(), std::mem::take(&mut before)));
    } else if words >= 150 {
        chapters.insert(0, ("Opening".into(), std::mem::take(&mut before)));
    }
    Manuscript {
        title: title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| fallback.to_string()),
        author,
        chapters: chapters
            .into_iter()
            .enumerate()
            .map(|(i, (t, body))| (if t.is_empty() { format!("Chapter {}", i + 1) } else { t }, body.join("\n\n")))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::{SimpleFileOptions, ZipWriter};

    fn titles(m: &Manuscript) -> Vec<&str> {
        m.chapters.iter().map(|(t, _)| t.as_str()).collect()
    }

    #[test]
    fn markdown_splits_at_the_repeated_heading_level() {
        let md = "# The Low Light\n\nBy A. March\n\n## Chapter 1: Salt\n\nJo lit\nthe lamp.\n\nShe waited.\n\n## Chapter 2: Ice\n\n### A scene\n\nThe sea froze.\n";
        let m = read("draft.md", md.as_bytes()).unwrap();
        assert_eq!(m.title, "The Low Light");
        assert_eq!(titles(&m), ["Salt", "Ice"]);
        assert_eq!(m.author, "A. March");
        assert_eq!(m.chapters[0].1, "Jo lit the lamp.\n\nShe waited.", "wrapped lines join");
        assert_eq!(m.chapters[1].1, "A scene\n\nThe sea froze.", "a deeper heading stays as text");
    }

    #[test]
    fn plain_text_splits_at_lines_that_read_like_chapters() {
        let txt = "THE LOW LIGHT\n\nPrologue\n\nThe sea was\nquiet.\n\nCHAPTER ONE\n\nJo lit the lamp.\n\nII\n\nShe waited.\n";
        let m = read("the_low_light.txt", txt.as_bytes()).unwrap();
        assert_eq!(m.title, "THE LOW LIGHT");
        assert_eq!(titles(&m), ["Prologue", "CHAPTER ONE", "II"]);
        assert_eq!(m.chapters[0].1, "The sea was quiet.");
        // Sentences that start like headings stay text.
        let m = read("x.txt", "Chapter 1\n\nPart of me wanted to go.\n\nBook two was better.\n\nMix.\n\nI\n\nGone.".as_bytes()).unwrap();
        assert_eq!(titles(&m), ["Chapter 1", "I"]);
        // A file with no blank lines: one paragraph per line.
        let m = read("notes.txt", "Chapter 1\nOne.\nTwo.\nChapter 2\nThree.".as_bytes()).unwrap();
        assert_eq!(m.title, "notes");
        assert_eq!(m.chapters, [("Chapter 1".into(), "One.\n\nTwo.".into()), ("Chapter 2".into(), "Three.".into())]);
    }

    #[test]
    fn text_without_headings_is_one_chapter_and_a_long_opening_is_kept() {
        let m = read("story.txt", "It was dark.\n\nThen light.".as_bytes()).unwrap();
        assert_eq!(m.title, "story");
        assert_eq!(m.chapters, [("Chapter 1".into(), "It was dark.\n\nThen light.".into())]);
        let long = format!("{}\n\nChapter 1\n\nJo.", "word ".repeat(160).trim());
        let m = read("x.md", long.as_bytes()).unwrap();
        assert_eq!(titles(&m), ["Opening", "Chapter 1"]);
        assert!(read("empty.txt", b"\n\n").is_err());
        assert!(read("book.pdf", b"%PDF").is_err());
    }

    fn docx_of(body: &str, title: &str) -> Vec<u8> {
        let mut z = ZipWriter::new(Cursor::new(Vec::new()));
        let o = SimpleFileOptions::default();
        z.start_file("word/document.xml", o).unwrap();
        write!(z, r#"<?xml version="1.0"?><w:document xmlns:w="x"><w:body>{body}</w:body></w:document>"#).unwrap();
        z.start_file("docProps/core.xml", o).unwrap();
        write!(z, "<cp:coreProperties><dc:title>{title}</dc:title><dc:creator>Anne March</dc:creator></cp:coreProperties>").unwrap();
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn word_headings_italics_and_the_document_title() {
        let h = |t: &str| format!(r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>"#);
        let body = format!(
            r#"{}<w:p><w:r><w:t xml:space="preserve">Jo read </w:t></w:r><w:r><w:rPr><w:i /></w:rPr><w:t>The Tides</w:t></w:r><w:r><w:t xml:space="preserve"> &amp; slept.</w:t></w:r></w:p><w:p/>{}<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Ice.</w:t></w:r><w:r><w:rPr><w:b w:val="0"/></w:rPr><w:t xml:space="preserve"> Then</w:t></w:r></w:p>"#,
            h("Chapter 1 – Salt"),
            h("Chapter 2")
        );
        let m = read("draft.docx", &docx_of(&body, "The Low Light")).unwrap();
        assert_eq!(m.title, "The Low Light");
        assert_eq!(titles(&m), ["Salt", "Chapter 2"]);
        assert_eq!(m.chapters[0].1, "Jo read *The Tides* & slept.");
        assert_eq!(m.chapters[1].1, "**Ice.** Then", "w:val=\"0\" turns bold off");
        assert_eq!(m.author, "Anne March");
        assert!(read("broken.docx", b"PK not really").is_err());
    }
}
