//! A manuscript in standard manuscript format, as a Word file: what agents
//! and editors ask for. Times New Roman 12, double spaced, one-inch margins,
//! every paragraph indented half an inch, a running header with the
//! author's surname, the title and the page number, a title page with the
//! word count and no header, and each chapter on a new page a third of the
//! way down. Built by hand as a zip, like the EPUB.
//!
//! Chapter headings use Word's "heading 1" style, made to look like the
//! rest of the text, so Word's navigation pane lists them and the file can
//! be imported back as a book.

use crate::domain::Meta;
use std::io::{Cursor, Write};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

use crate::Result;
use crate::domain::structure;
use crate::json::{arr_ref, s};
use crate::model::language;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

static PARA_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n{2,}").unwrap());
static BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:[*#~⁂·-]\s*){1,5}$").unwrap());
/// `**bold**`, `*italic*` or `_italic_`, as the editor and the EPUB read them.
static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*(.+?)\*\*|\*([^*\s][^*]*?)\*|\b_([^_]+?)_\b").unwrap());

/// One run of text, with its look.
fn run(text: &str, bold: bool, italic: bool) -> String {
    let props = match (bold, italic) {
        (false, false) => String::new(),
        _ => format!("<w:rPr>{}{}</w:rPr>", if bold { "<w:b/>" } else { "" }, if italic { "<w:i/>" } else { "" }),
    };
    // A line break inside a paragraph stays a line break.
    let pieces: Vec<String> = text.split('\n').map(|t| format!(r#"<w:t xml:space="preserve">{}</w:t>"#, esc(t))).collect();
    format!("<w:r>{props}{}</w:r>", pieces.join("<w:br/>"))
}

/// A paragraph's text as runs, its marks turned into bold and italic.
fn runs(text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for c in MARK.captures_iter(text) {
        let m = c.get(0).unwrap();
        out.push_str(&run(&text[at..m.start()], false, false));
        match (c.get(1), c.get(2).or(c.get(3))) {
            (Some(b), _) => out.push_str(&run(b.as_str(), true, false)),
            (_, Some(i)) => out.push_str(&run(i.as_str(), false, true)),
            _ => {}
        }
        at = m.end();
    }
    out.push_str(&run(&text[at..], false, false));
    out
}

fn para(props: &str, body: &str) -> String {
    format!("<w:p><w:pPr>{props}</w:pPr>{body}</w:p>")
}

/// "about 82,000 words": to the nearest thousand for a novel, the nearest
/// hundred for something shorter, as manuscripts give it.
pub fn word_count_line(words: usize) -> String {
    let step = if words >= 10_000 { 1000 } else { 100 };
    let n = ((words + step / 2) / step * step).max(step);
    let digits = n.to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("about {grouped} words")
}

/// The author's surname, for the running header: the last word of their name.
fn surname(author: &str) -> &str {
    author.split_whitespace().last().unwrap_or("")
}

/// The body of `word/document.xml`: the title page, then each written
/// chapter on a new page, then "END".
fn document(book: &Value, unit: &str) -> String {
    let Meta { title, author, .. } = Meta::read(&book["meta"]);
    let chapters: Vec<&Value> = arr_ref(&book["outline"], "chapters").iter().filter(|c| !s(c, "content").trim().is_empty()).collect();
    let words: usize = chapters.iter().map(|c| structure::word_count(&s(c, "content"))).sum();
    let mut body = String::new();
    // Title page: the author and the length up top, the title halfway down.
    let left = if author.trim().is_empty() { "Your name" } else { author.trim() };
    body.push_str(&para(
        r#"<w:spacing w:line="240" w:lineRule="auto"/><w:tabs><w:tab w:val="right" w:pos="9360"/></w:tabs>"#,
        &format!(r#"{}<w:r><w:tab/></w:r>{}"#, run(left, false, false), run(&word_count_line(words), false, false)),
    ));
    body.push_str(&para(
        r#"<w:pStyle w:val="Title"/><w:spacing w:before="4320"/><w:jc w:val="center"/>"#,
        &run(title.trim(), false, false),
    ));
    if !author.trim().is_empty() {
        body.push_str(&para(r#"<w:jc w:val="center"/>"#, &run(&format!("by {}", author.trim()), false, false)));
    }
    for (n, ch) in chapters.iter().enumerate() {
        let name = s(ch, "title");
        // The store names an empty title "Untitled chapter": a manuscript numbers it.
        let untitled = name.trim().is_empty() || name.trim().to_lowercase().starts_with("untitled");
        let heading = if untitled { format!("{unit} {}", n + 1) } else { name.trim().to_string() };
        body.push_str(&para(r#"<w:pStyle w:val="Heading1"/><w:pageBreakBefore/>"#, &run(&heading, false, false)));
        for block in PARA_SPLIT.split(&s(ch, "content").replace("\r\n", "\n")).map(str::trim).filter(|b| !b.is_empty()) {
            if BREAK.is_match(block) {
                body.push_str(&para(r#"<w:jc w:val="center"/>"#, &run("#", false, false)));
            } else {
                body.push_str(&para("", &runs(block)));
            }
        }
    }
    body.push_str(&para(r#"<w:jc w:val="center"/>"#, &run("END", false, false)));
    body
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#;

const DOC_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/></Relationships>"#;

/// Times New Roman 12, double spaced, paragraphs indented half an inch; the
/// title and chapter headings centred in the same type, a chapter a third
/// of the way down its page.
fn styles(lang: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:cs="Times New Roman" w:eastAsia="Times New Roman"/><w:sz w:val="24"/><w:szCs w:val="24"/><w:lang w:val="{lang}" w:bidi="{lang}" w:eastAsia="{lang}"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="480" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:pPr><w:ind w:firstLine="720"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:jc w:val="center"/><w:ind w:firstLine="0"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="3840" w:after="480"/><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:outlineLvl w:val="0"/></w:pPr></w:style></w:styles>"#
    )
}

fn header(surname: &str, title: &str) -> String {
    let who = if surname.is_empty() { String::new() } else { format!("{} / ", esc(surname)) };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:p><w:pPr><w:jc w:val="right"/><w:ind w:firstLine="0"/><w:spacing w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:t xml:space="preserve">{who}{} / </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>2</w:t></w:r></w:fldSimple></w:p></w:hdr>"#,
        esc(&title.to_uppercase())
    )
}

fn core(title: &str, author: &str, lang: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><dc:language>{lang}</dc:language></cp:coreProperties>"#,
        esc(title),
        esc(author)
    )
}

/// The manuscript of a book as returned by `Store::get_book`, as a .docx.
/// `unit` names an untitled chapter ("Chapter", "Spread").
pub fn build(book: &Value, unit: &str) -> Result<Vec<u8>> {
    let Meta { title, author, language, .. } = Meta::read(&book["meta"]);
    // Word's spelling and hyphenation follow this; it has always said US English.
    let lang = if language.trim().is_empty() { "en-US".to_string() } else { esc(language::tag(&language)) };
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>{}<w:sectPr><w:headerReference w:type="default" r:id="rId2"/><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/><w:titlePg/></w:sectPr></w:body></w:document>"#,
        document(book, unit)
    );
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, bytes) in [
        ("[Content_Types].xml", CONTENT_TYPES.to_string()),
        ("_rels/.rels", RELS.to_string()),
        ("word/_rels/document.xml.rels", DOC_RELS.to_string()),
        ("word/document.xml", doc),
        ("word/styles.xml", styles(&lang)),
        ("word/header1.xml", header(surname(&author), title.trim())),
        ("docProps/core.xml", core(title.trim(), author.trim(), &lang)),
    ] {
        z.start_file(name, opts)?;
        z.write_all(bytes.as_bytes())?;
    }
    Ok(z.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_counts_are_rounded_as_manuscripts_give_them() {
        assert_eq!(word_count_line(81_640), "about 82,000 words");
        assert_eq!(word_count_line(4_230), "about 4,200 words");
        assert_eq!(word_count_line(7), "about 100 words");
        assert_eq!(word_count_line(1_234_567), "about 1,235,000 words");
    }

    #[test]
    fn marks_become_bold_and_italic_runs() {
        let r = runs("She read *The Tides* & **slept**.\nThen _woke_.");
        assert!(r.contains(r#"<w:rPr><w:i/></w:rPr><w:t xml:space="preserve">The Tides</w:t>"#), "{r}");
        assert!(r.contains(r#"<w:rPr><w:b/></w:rPr><w:t xml:space="preserve">slept</w:t>"#), "{r}");
        assert!(r.contains("&amp;") && r.contains("<w:br/>"), "{r}");
        assert!(r.contains(r#"<w:i/></w:rPr><w:t xml:space="preserve">woke</w:t>"#), "{r}");
        // An asterisk that isn't a mark stays.
        assert!(runs("5 * 3").contains("5 * 3"));
    }
}
