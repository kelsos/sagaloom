//! KDP-ready EPUB 3, built by hand as a zip. The book's type, chapter
//! openings, scene breaks and placed art carry over; trim and paper colour
//! don't, because an EPUB reflows to the reader's device.

use crate::domain::Meta;
use std::collections::HashMap;

use futures::future::join_all;
use std::io::{Cursor, Write};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

use crate::Result;
use crate::json::{arr_ref, or, s, str_or};
use crate::model::language;
use crate::store::{EXT_BY_MIME, Store};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

static BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\*{3}|-{3}|#{1,3}|·{3})$").unwrap());
static BOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*(.+?)\*\*").unwrap());
// As the app reads them (src/lib/read.ts): an underscore inside a word, as
// in snake_case, is left alone.
static ITALIC_STAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[^*])\*([^*\s][^*]*?)\*").unwrap());
static ITALIC_UNDER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b_([^_]+?)_\b").unwrap());
static PARA_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n{2,}").unwrap());

/// Minimal prose-markdown → XHTML: blank lines split paragraphs, **bold**,
/// *italic* and _italic_ are honoured, everything else is escaped. Each block
/// is its own string, so pictures can go in between.
fn prose_blocks(md: &str, scene_break: &str) -> Vec<String> {
    let md = md.replace("\r\n", "\n");
    PARA_SPLIT
        .split(&md)
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .enumerate()
        .map(|(i, b)| {
            if BREAK.is_match(b) {
                return if scene_break == "(blank line)" {
                    "<p class=\"sep\">&#160;</p>".to_string()
                } else {
                    format!("<p class=\"sep\">{}</p>", esc(if scene_break.is_empty() { "* * *" } else { scene_break }))
                };
            }
            let t = esc(b).replace('\n', "<br/>");
            let t = BOLD.replace_all(&t, "<strong>$1</strong>");
            let t = ITALIC_STAR.replace_all(&t, "$1<em>$2</em>");
            let t = ITALIC_UNDER.replace_all(&t, "<em>$1</em>");
            format!("<p{}>{t}</p>", if i == 0 { " class=\"first\"" } else { "" })
        })
        .collect()
}

const ROMAN: &[(u32, &str)] = &[
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
];
const WORDS: &[&str] = &[
    "Zero",
    "One",
    "Two",
    "Three",
    "Four",
    "Five",
    "Six",
    "Seven",
    "Eight",
    "Nine",
    "Ten",
    "Eleven",
    "Twelve",
    "Thirteen",
    "Fourteen",
    "Fifteen",
    "Sixteen",
    "Seventeen",
    "Eighteen",
    "Nineteen",
    "Twenty",
    "Twenty-one",
    "Twenty-two",
    "Twenty-three",
    "Twenty-four",
    "Twenty-five",
    "Twenty-six",
    "Twenty-seven",
    "Twenty-eight",
    "Twenty-nine",
    "Thirty",
];

fn roman(mut n: u32) -> String {
    let mut out = String::new();
    for (k, sym) in ROMAN {
        while n >= *k {
            out.push_str(sym);
            n -= k;
        }
    }
    out
}

fn chapter_label(design: &Value, n: u32) -> String {
    let o = &design["opener"];
    let body = match o["numbering"].as_str().unwrap_or("roman") {
        "none" => return String::new(),
        "roman" => roman(n),
        "words" => WORDS.get(n as usize).map(|w| w.to_string()).unwrap_or(n.to_string()),
        _ => n.to_string(),
    };
    let label = s(o, "label");
    if label.is_empty() { body } else { format!("{label} {body}") }
}

/// A stylesheet built rule by rule. Declarations that come out empty are
/// left out, so optional settings need no special cases at the call site.
#[derive(Default)]
struct Sheet(String);

impl Sheet {
    fn rule<S: AsRef<str>>(&mut self, selector: &str, decls: &[S]) -> &mut Self {
        let body: Vec<&str> = decls.iter().map(AsRef::as_ref).filter(|d| !d.is_empty()).collect();
        if !body.is_empty() {
            self.0.push_str(&format!("{selector} {{ {}; }}\n", body.join("; ")));
        }
        self
    }
}

/// The book's design as reflowable CSS. An e-reader picks the page size,
/// margins and colours, so this carries only what travels: the typeface and
/// its setting, chapter openings, scene breaks, placed art and the title page.
fn build_css(design: &Value, font_href: Option<&str>) -> String {
    let ty = &design["type"];
    let opener = &design["opener"];
    let num = |v: &Value, fallback: f64| v.as_f64().unwrap_or(fallback);
    let leading = num(&ty["leading"], 1.5);
    let style = opener["style"].as_str().unwrap_or("classic");
    let side = if opener["align"] == "left" { "left" } else { "center" };
    let mut css = Sheet::default();

    let family = match font_href {
        Some(href) => {
            css.0.push_str(&format!("@font-face {{ font-family: \"SagaloomBody\"; src: url(\"{href}\"); }}\n"));
            format!("font-family: \"SagaloomBody\", {}", s(ty, "stack"))
        }
        None => format!("font-family: {}", s(ty, "stack")),
    };
    let tracking = num(&ty["tracking"], 0.0);
    css.rule(
        "body",
        &[
            family,
            format!("line-height: {leading}"),
            if tracking == 0.0 { String::new() } else { format!("letter-spacing: {tracking}em") },
            "margin: 0 3%".into(),
        ],
    );

    // Chapter openings: the sink is a share of the page in print; here it
    // becomes space above the heading.
    let (size, weight) = match style {
        "modern" => ("1.75em", "600"),
        "plain" => ("1.15em", "normal"),
        _ => ("1.5em", "normal"),
    };
    css.rule(
        "h1",
        &[
            format!("text-align: {side}"),
            format!("margin: {:.1}em 0 1.5em", num(&opener["drop"], 0.2) * 7.0),
            format!("font-size: {size}"),
            format!("font-weight: {weight}"),
            "line-height: 1.25".into(),
        ],
    );
    let small = |size: &str, spacing: &str, extra: &str| {
        vec![
            "display: block".to_string(),
            format!("font-size: {size}"),
            format!("letter-spacing: {spacing}"),
            "font-weight: normal".into(),
            extra.to_string(),
        ]
    };
    css.rule("h1 .num", &small(".5em", ".18em", "text-transform: uppercase; margin-bottom: .75em"));
    css.rule("h1 .orn", &small(".65em", ".25em", "margin-top: .6em"));
    css.rule(
        "h1 .rule",
        &[
            "display: block".to_string(),
            "width: 3em".into(),
            "border-top: 1px solid currentColor".into(),
            format!("margin: .6em {}", if side == "left" { "0" } else { "auto" }),
        ],
    );

    // Paragraphs: indented after the first, as set in the design.
    css.rule(
        "p",
        &[
            format!("margin: 0 0 {}em", num(&ty["spacing"], 0.0)),
            format!("text-indent: {}em", num(&ty["indent"], 1.5)),
            format!("text-align: {}", if ty["align"] == "left" { "left" } else { "justify" }),
            if ty["hyphens"].as_bool().unwrap_or(false) { "hyphens: auto; -webkit-hyphens: auto".into() } else { String::new() },
            "orphans: 2; widows: 2".into(),
        ],
    );
    css.rule("p.first", &["text-indent: 0"]);
    match ty["firstLine"].as_str().unwrap_or("plain") {
        "dropcap" => {
            // From the first line's cap height to the last line's baseline.
            // A capital is about 0.7 of its type size, hence the 1.43.
            let lines = num(&ty["dropcapLines"], 3.0).max(2.0);
            css.rule(
                "p.first::first-letter",
                &[format!(
                    "float: left; font-size: {:.2}em; line-height: .8; margin: .06em .08em 0 0",
                    (lines - 1.0) * leading * 1.43 + 1.0
                )],
            );
        }
        "raised" => {
            css.rule("p.first::first-letter", &["font-size: 2.2em; line-height: 1"]);
        }
        "smallcaps" => {
            css.rule("p.first::first-line", &["font-variant: small-caps; letter-spacing: .06em"]);
        }
        _ => {}
    }
    css.rule("p.sep", &["text-align: center; text-indent: 0; margin: 1.5em 0; letter-spacing: .3em"]);

    // Placed art. Each figure carries its own width; full-width ones don't.
    css.rule("figure", &["margin: 1em 0; padding: 0"]);
    css.rule("figure img", &["display: block; width: 100%; height: auto"]);
    css.rule("figcaption", &["margin-top: .5em; font-size: .75em; font-style: italic; text-align: center; text-indent: 0"]);
    css.rule("figure.side-left", &["float: left; margin: .25em 1.2em .75em 0"]);
    css.rule("figure.side-right", &["float: right; margin: .25em 0 .75em 1.2em"]);
    css.rule("figure.side-center", &["margin: 1em auto"]);
    css.rule("figure.side-full, figure.side-bleed", &["width: 100%"]);

    css.rule(".title-page", &["text-align: center; padding-top: 30%"]);
    css.rule(".title-page h1", &["margin: 0; font-size: 2em"]);
    css.rule(".title-page .author", &["margin-top: 1.5em; font-size: 1.15em; font-style: italic"]);
    css.0
}

fn xhtml(lang: &str, title: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" {lang}>\n<head><meta charset=\"utf-8\"/><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/></head>\n<body>{body}</body></html>",
        esc(title)
    )
}

/// The EPUB media type for an asset file: the store's own table, restricted
/// to the kind of file the EPUB slot takes.
fn mime_for(ext: &str, font: bool) -> Option<&'static str> {
    EXT_BY_MIME.iter().find(|(m, e)| *e == ext && m.starts_with(if font { "font/" } else { "image/" })).map(|(m, _)| *m)
}

fn figure(p: &Value, href: &str, alt: &str) -> String {
    let caption = s(p, "caption");
    let side = s(p, "side");
    let width = if matches!(side.as_str(), "full" | "bleed") {
        String::new()
    } else {
        format!(" style=\"width:{}%\"", p["width"].as_f64().unwrap_or(42.0))
    };
    format!(
        "<figure class=\"side-{side}\"{width}><img src=\"{href}\" alt=\"{}\"/>{}</figure>",
        esc(alt),
        if caption.is_empty() { String::new() } else { format!("<figcaption>{}</figcaption>", esc(&caption)) },
    )
}

/// An asset to embed: its EPUB path, media type and bytes.
struct Embed {
    href: String,
    item_id: String,
    mime: &'static str,
    bytes: Vec<u8>,
}

/// Build the EPUB for a book as returned by [`Store::get_book`]. Asset bytes
/// are read here; the zip is assembled on a blocking thread.
pub async fn build(store: &Store, book: Value) -> Result<Vec<u8>> {
    let book_id = Meta::read(&book["meta"]).id;
    let assets = arr_ref(&book, "assets");
    let placed: Vec<&Value> =
        arr_ref(&book["art"], "placements").iter().filter_map(|p| assets.iter().find(|a| a["id"] == p["assetId"])).collect();
    let font = book["design"]["type"]["fontId"]
        .as_str()
        .and_then(|f| f.strip_prefix("upload:"))
        .and_then(|fid| assets.iter().find(|a| a["id"] == fid));

    // Read every embedded asset at once.
    let wanted: Vec<(&Value, bool)> = placed.into_iter().map(|a| (a, false)).chain(font.map(|a| (a, true))).collect();
    let book_id = &book_id;
    let read = join_all(wanted.into_iter().map(|(asset, is_font)| async move {
        let aid = s(asset, "id");
        let file = s(asset, "file");
        let ext = file.rfind('.').map(|i| file[i..].to_lowercase()).unwrap_or_default();
        let mime = mime_for(&ext, is_font)?;
        let bytes = store.asset_bytes(book_id, asset).await?;
        let folder = if is_font { "fonts" } else { "art" };
        Some((aid.clone(), Embed { href: format!("{folder}/{aid}{ext}"), item_id: format!("{folder}-{aid}"), mime, bytes }))
    }))
    .await;
    let embeds: HashMap<String, Embed> = read.into_iter().flatten().collect();
    let font_href = font.and_then(|a| embeds.get(&s(a, "id"))).map(|e| e.href.clone());

    tokio::task::spawn_blocking(move || build_zip(&book, &embeds, font_href.as_deref())).await?
}

fn put(z: &mut ZipWriter<Cursor<Vec<u8>>>, name: impl Into<String>, opts: SimpleFileOptions, bytes: &[u8]) -> Result<()> {
    z.start_file(name.into(), opts)?;
    z.write_all(bytes)?;
    Ok(())
}

fn build_zip(book: &Value, embeds: &HashMap<String, Embed>, font_href: Option<&str>) -> Result<Vec<u8>> {
    let meta = Meta::read(&book["meta"]);
    let design = &book["design"];
    let book_id = &meta.id;
    let assets = arr_ref(book, "assets");
    let all_chapters = arr_ref(&book["outline"], "chapters");
    let placements: Vec<&Value> = arr_ref(&book["art"], "placements").iter().filter(|p| embeds.contains_key(&s(p, "assetId"))).collect();

    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    // mimetype MUST be first and uncompressed.
    put(&mut z, "mimetype", stored, b"application/epub+zip")?;
    put(
        &mut z,
        "META-INF/container.xml",
        deflated,
        br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#,
    )?;

    // Images and fonts are already compressed; store them as they are.
    let mut extra_items = Vec::new();
    for e in embeds.values() {
        put(&mut z, format!("OEBPS/{}", e.href), stored, &e.bytes)?;
        extra_items.push(format!("<item id=\"{}\" href=\"{}\" media-type=\"{}\"/>", e.item_id, e.href, e.mime));
    }
    extra_items.sort();
    let href_of = |p: &Value| embeds.get(&s(p, "assetId")).map(|e| e.href.as_str());

    let (title, author) = (&meta.title, &meta.author);
    let lang = language::html_attrs(&meta.language);
    put(&mut z, "OEBPS/style.css", deflated, build_css(design, font_href).as_bytes())?;
    put(
        &mut z,
        "OEBPS/title.xhtml",
        deflated,
        xhtml(
            &lang,
            title,
            &format!(
                "<div class=\"title-page\"><h1>{}</h1>{}</div>",
                esc(title),
                if author.is_empty() { String::new() } else { format!("<div class=\"author\">{}</div>", esc(author)) }
            ),
        )
        .as_bytes(),
    )?;

    let mut manifest = Vec::new();
    let mut spine = vec!["title".to_string()];
    let mut nav = Vec::new();
    let o = &design["opener"];
    let opener_style = o["style"].as_str().unwrap_or("classic");
    let scene_break = s(&design["furniture"], "sceneBreak");
    // Labels count from the chapter's place in the outline (`pos`), not from
    // its place among the written ones: an empty chapter left out of the book
    // leaves a gap in the numbers instead of shifting every later chapter.
    let written = all_chapters.iter().enumerate().filter(|(_, c)| !s(c, "content").trim().is_empty());
    for (i, (pos, ch)) in written.enumerate() {
        let n = i + 1;
        let fname = format!("chap-{n}.xhtml");
        let ch_title = str_or(ch, "title", &format!("Chapter {n}"));
        let label = chapter_label(design, pos as u32 + 1);
        let heading = format!(
            "<h1>{}{}{}{}</h1>",
            if label.is_empty() { String::new() } else { format!("<span class=\"num\">{}</span>", esc(&label)) },
            if opener_style == "rule" { "<span class=\"rule\"></span>" } else { "" },
            esc(&ch_title),
            if matches!(opener_style, "classic" | "ornament") {
                format!("<span class=\"orn\">{}</span>", esc(&s(o, "ornament")))
            } else {
                String::new()
            },
        );
        let blocks = prose_blocks(&s(ch, "content"), &scene_break);
        let para = |p: &Value| p["para"].as_f64().unwrap_or(0.0) as usize;
        let mut mine: Vec<&&Value> = placements.iter().filter(|p| p["chapterId"] == ch["id"]).collect();
        mine.sort_by_key(|p| para(p));
        let alt_for = |p: &Value| {
            let c = s(p, "caption");
            if !c.is_empty() { c } else { assets.iter().find(|a| a["id"] == p["assetId"]).map(|a| s(a, "name")).unwrap_or_default() }
        };
        let mut out = Vec::new();
        for (bi, b) in blocks.iter().enumerate() {
            for p in mine.iter().filter(|p| para(p) == bi) {
                if let Some(href) = href_of(p) {
                    out.push(figure(p, href, &alt_for(p)));
                }
            }
            out.push(b.clone());
        }
        if !blocks.is_empty() {
            for p in mine.iter().filter(|p| para(p) >= blocks.len()) {
                if let Some(href) = href_of(p) {
                    out.push(figure(p, href, &s(p, "caption")));
                }
            }
        }
        put(
            &mut z,
            format!("OEBPS/{fname}"),
            deflated,
            xhtml(&lang, &ch_title, &format!("<section epub:type=\"chapter\">{heading}\n{}\n</section>", out.join("\n"))).as_bytes(),
        )?;
        manifest.push(format!("<item id=\"chap{n}\" href=\"{fname}\" media-type=\"application/xhtml+xml\"/>"));
        spine.push(format!("chap{n}"));
        nav.push(format!("<li><a href=\"{fname}\">{}</a></li>", esc(&ch_title)));
    }

    put(&mut z, "OEBPS/nav.xhtml", deflated, format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" {lang}><head><meta charset=\"utf-8\"/><title>Contents</title></head>\n<body><nav epub:type=\"toc\" id=\"toc\"><h1>Contents</h1><ol>{}</ol></nav></body></html>",
        nav.join("")
    ).as_bytes())?;

    let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    let genre = &meta.genre;
    let opf = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="bookid">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="bookid">urn:uuid:{}</dc:identifier>
<dc:title>{}</dc:title>
<dc:creator>{}</dc:creator>
<dc:language>{}</dc:language>
{}
<meta property="dcterms:modified">{now}</meta>
</metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="css" href="style.css" media-type="text/css"/>
<item id="title" href="title.xhtml" media-type="application/xhtml+xml"/>
{}
{}
</manifest>
<spine{}>
{}
</spine>
</package>"#,
        esc(book_id),
        esc(title),
        esc(or(author, "Unknown")),
        esc(language::tag(&meta.language)),
        if genre.is_empty() { String::new() } else { format!("<dc:subject>{}</dc:subject>", esc(genre)) },
        extra_items.join("\n"),
        manifest.join("\n"),
        if language::is_rtl(&meta.language) { " page-progression-direction=\"rtl\"" } else { "" },
        spine.iter().map(|id| format!("<itemref idref=\"{id}\"/>")).collect::<Vec<_>>().join("\n"),
    );
    put(&mut z, "OEBPS/content.opf", deflated, opf.as_bytes())?;
    Ok(z.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prose_markup() {
        let b = prose_blocks("Hello **bold** and *it* & _u_\n\n***\n\nNext <tag>", "· · ·");
        assert_eq!(b[0], "<p class=\"first\">Hello <strong>bold</strong> and <em>it</em> &amp; <em>u</em></p>");
        assert_eq!(b[1], "<p class=\"sep\">· · ·</p>");
        assert_eq!(b[2], "<p>Next &lt;tag&gt;</p>");
        // As the app reads them: an underscore inside a word stays.
        let b = prose_blocks("Jo kept _Pickwick_ notes in snake_case_name files and *never* * apart *", "");
        assert_eq!(b[0], "<p class=\"first\">Jo kept <em>Pickwick</em> notes in snake_case_name files and <em>never</em> * apart *</p>");
    }

    #[test]
    fn stylesheet_follows_the_design() {
        let mut d = crate::design::normalize_design(&serde_json::json!({}));
        d["type"]["firstLine"] = "dropcap".into();
        d["type"]["hyphens"] = true.into();
        let css = build_css(&d, Some("fonts/f.woff2"));
        assert!(css.starts_with("@font-face { font-family: \"SagaloomBody\"; src: url(\"fonts/f.woff2\"); }"));
        assert!(css.contains("p.first::first-letter { float: left;"));
        assert!(css.contains("hyphens: auto"));
        d["type"]["firstLine"] = "smallcaps".into();
        d["type"]["tracking"] = 0.0.into();
        let css = build_css(&d, None);
        assert!(!css.contains("@font-face") && !css.contains("first-letter") && css.contains("font-variant: small-caps"));
        assert!(!css.contains("letter-spacing: 0em"));
    }

    #[test]
    fn full_width_art_has_no_set_width() {
        let p = serde_json::json!({ "side": "full", "width": 40, "caption": "The garret" });
        assert_eq!(
            figure(&p, "art/a.png", "x"),
            "<figure class=\"side-full\"><img src=\"art/a.png\" alt=\"x\"/><figcaption>The garret</figcaption></figure>"
        );
        let p = serde_json::json!({ "side": "left", "width": 40 });
        assert!(figure(&p, "art/a.png", "x").starts_with("<figure class=\"side-left\" style=\"width:40%\">"));
    }

    #[test]
    fn labels() {
        let d = crate::design::normalize_design(&serde_json::json!({}));
        assert_eq!(chapter_label(&d, 14), "Chapter Fourteen");
        let d = crate::design::preset_design("heirloom");
        assert_eq!(chapter_label(&d, 14), "Chapter XIV");
    }
}
