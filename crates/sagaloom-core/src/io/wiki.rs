//! Reading a character or place from a MediaWiki wiki: a Fandom wiki,
//! Wikipedia, or any other that serves `api.php`. A page's infobox becomes
//! facts as it stands; its opening and its few sections about what someone
//! or somewhere is like (not the long plot history) become prose for the
//! model to read. Fandom text is CC BY-SA, so what's taken keeps its link.

use std::sync::{Arc, LazyLock, Mutex};

use regex::Regex;
use reqwest::Url;
use serde_json::{Value, json};

use crate::json::{arr_ref, s};
use crate::{Error, Result};

/// What's sent as the user agent: wikis ask automated clients to say what they are.
const AGENT: &str = "Sagaloom (story bible import)";

/// The longest a wiki has to answer: it's a lookup, and the author is waiting.
const WIKI_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Most of a page's prose the model is shown: enough for the opening and a
/// few sections, small enough for a local model to read in about a minute.
const PROSE: usize = 5000;

/// A page, read.
pub struct Page {
    pub title: String,
    pub url: String,
    /// The infobox's fields that say something, as (label, value).
    pub infobox: Vec<(String, String)>,
    /// The opening and the sections worth reading, as plain text.
    pub prose: String,
    /// From a character's Relationships section: each person, and the
    /// opening of what it says about them.
    pub relations: Vec<(String, String)>,
    /// Lines the page shows them saying: quotes and dialogue they speak.
    pub lines: Vec<String>,
}

/// The `api.php` addresses to try for what the author typed: a host
/// ("harrypotter.fandom.com"), a site URL, or the API's own URL. Fandom
/// serves it at `/api.php`, Wikipedia at `/w/api.php`.
fn endpoints(wiki: &str) -> Result<Vec<Url>> {
    let w = wiki.trim();
    if w.is_empty() {
        return Err(Error::BadRequest("Name the wiki first, like harrypotter.fandom.com.".into()));
    }
    let base = match w.split_once("://") {
        Some(("http" | "https", rest)) if !rest.is_empty() => w.to_string(),
        Some(_) => return Err(Error::BadRequest(format!("“{w}” isn't a wiki address."))),
        None => format!("https://{w}"),
    };
    let base = base.trim_end_matches('/');
    let url = Url::parse(base).map_err(|_| Error::BadRequest(format!("“{w}” isn't a wiki address.")))?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err(Error::BadRequest(format!("“{w}” isn't a wiki address.")));
    }
    if url.path().ends_with("api.php") {
        return Ok(vec![url]);
    }
    let root = base.trim_end_matches('/');
    Ok(["api.php", "w/api.php"].iter().filter_map(|p| Url::parse(&format!("{root}/{p}")).ok()).collect())
}

/// Where a MediaWiki site says its API is: every page's head links it as
/// "EditURI" (stardewvalleywiki.com's is at /mediawiki/api.php).
async fn discover(http: &reqwest::Client, any: &Url) -> Option<Url> {
    let mut root = any.clone();
    root.set_path("/");
    root.set_query(None);
    let html = http.get(root.clone()).header("user-agent", AGENT).timeout(WIKI_TIMEOUT).send().await.ok()?.text().await.ok()?;
    named_api(&root, &html)
}

/// The API a page's head names, read against the site's root.
fn named_api(root: &Url, html: &str) -> Option<Url> {
    let tag = LINK_TAG.find_iter(html).map(|m| m.as_str()).find(|t| t.to_lowercase().contains(r#"rel="edituri""#))?;
    let href = HREF.captures(tag)?.get(1)?.as_str().replace("&amp;", "&");
    let mut api = root.join(&href).ok()?;
    api.set_query(None);
    api.path().ends_with("api.php").then_some(api)
}

/// One API call: the first endpoint that answers with JSON wins; when none
/// of the usual places does, the one the site itself names.
async fn call(http: &reqwest::Client, wiki: &str, params: &[(&str, &str)]) -> Result<(Url, Value)> {
    let mut last = String::from("no answer");
    let mut tries = endpoints(wiki)?;
    let (mut at, mut asked) = (0, false);
    loop {
        if at == tries.len() {
            if asked {
                break;
            }
            asked = true;
            match discover(http, &tries[0]).await {
                Some(u) if !tries.contains(&u) => tries.push(u),
                _ => break,
            }
        }
        let endpoint = tries[at].clone();
        at += 1;
        let mut url = endpoint.clone();
        url.query_pairs_mut().extend_pairs(params).append_pair("format", "json").append_pair("formatversion", "2");
        let res = match http.get(url).header("user-agent", AGENT).timeout(WIKI_TIMEOUT).send().await {
            Ok(r) => r,
            Err(e) => {
                last = e.to_string();
                continue;
            }
        };
        if !res.status().is_success() {
            last = format!("HTTP {}", res.status());
            continue;
        }
        match res.json::<Value>().await {
            Ok(v) if v.get("error").is_some() => {
                return Err(Error::BadRequest(format!("The wiki said: {}", s(&v["error"], "info"))));
            }
            Ok(v) => return Ok((endpoint, v)),
            Err(_) => last = "not a MediaWiki API".into(),
        }
    }
    Err(Error::Upstream(format!("Couldn't read that wiki ({last}). Check its address, like harrypotter.fandom.com.")))
}

/// Pages matching `q`: title and a plain snippet.
pub async fn search(http: &reqwest::Client, wiki: &str, q: &str) -> Result<Vec<Value>> {
    let (_, v) = call(http, wiki, &[("action", "query"), ("list", "search"), ("srsearch", q), ("srlimit", "8")]).await?;
    Ok(arr_ref(&v["query"], "search")
        .iter()
        .map(|r| json!({ "title": s(r, "title"), "snippet": inline(&strip_tags(&s(r, "snippet"))) }))
        .collect())
}

/// A page's wikitext, read into infobox facts and prose about a `kind`
/// (character, location or lore).
pub async fn page(http: &reqwest::Client, wiki: &str, title: &str, kind: &str) -> Result<Page> {
    let (endpoint, v) =
        call(http, wiki, &[("action", "parse"), ("page", title), ("prop", "wikitext|properties"), ("redirects", "1")]).await?;
    let title = s(&v["parse"], "title");
    let wikitext = s(&v["parse"], "wikitext");
    if wikitext.trim().is_empty() {
        return Err(Error::NotFound(format!("“{title}” has no text on that wiki.")));
    }
    // The page's own address, as the wiki gives it; failing that, the usual
    // "/wiki/Title" beside the API.
    let info = call(http, wiki, &[("action", "query"), ("prop", "info"), ("inprop", "url"), ("titles", &title)]).await;
    let url = info.ok().and_then(|(_, v)| arr_ref(&v["query"], "pages").first().map(|p| s(p, "fullurl"))).filter(|u| !u.is_empty());
    let url = url.unwrap_or_else(|| {
        let mut u = endpoint;
        u.set_query(None);
        let path = u.path().trim_end_matches("api.php").trim_end_matches("w/").to_string();
        u.set_path(&format!("{path}wiki/{}", title.replace(' ', "_")));
        u.to_string()
    });
    let r = read(&wikitext, kind, &title);
    // Fandom keeps the infobox as it shows it, labels and all, even when
    // its fields live in a template of their own ("{{Eleven infobox}}").
    let shown = portable(v["parse"]["properties"]["infoboxes"].as_str().unwrap_or_default());
    let infobox = if shown.is_empty() { r.infobox } else { shown };
    Ok(Page { title, url, infobox, prose: r.prose, relations: r.relations, lines: r.lines })
}

/// A page with what the model made of it: its facts (`said`) and the people
/// in its Relationships section (`related`).
pub struct Cached {
    pub page: Page,
    pub said: crate::model::answers::WikiFacts,
    pub related: crate::model::answers::WikiRelations,
}

/// How many pages are kept read.
const KEPT: usize = 50;

/// Pages read before, kept while the app runs, so opening one again costs
/// no model calls. The proposal is still made fresh each time, since the
/// bible may have changed.
#[derive(Default)]
pub struct Cache(Mutex<Vec<(String, Arc<Cached>)>>);

impl Cache {
    /// What a read depends on: the page as asked for, the kind of entry, the
    /// model and the canon it's told about.
    pub fn key(wiki: &str, title: &str, kind: &str, model: &str, fandom: &str) -> String {
        let wiki = wiki.trim().to_lowercase();
        let wiki = wiki.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/');
        let title = title.trim().replace('_', " ").to_lowercase();
        [wiki, &title, kind, model, fandom.trim()].join("\n")
    }

    pub fn get(&self, key: &str) -> Option<Arc<Cached>> {
        let mut kept = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let i = kept.iter().position(|(k, _)| k == key)?;
        // The most recently used go last, the first to go first.
        let hit = kept.remove(i);
        let read = hit.1.clone();
        kept.push(hit);
        Some(read)
    }

    pub fn put(&self, key: String, read: Cached) -> Arc<Cached> {
        let read = Arc::new(read);
        let mut kept = self.0.lock().unwrap_or_else(|e| e.into_inner());
        kept.retain(|(k, _)| *k != key);
        if kept.len() >= KEPT {
            kept.remove(0);
        }
        kept.push((key, read.clone()));
        read
    }
}

// ---------------------------------------------------------------- reading ----

static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->").unwrap());
static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<ref[^>]*/>|<ref[^>]*>.*?</ref>").unwrap());
static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    let tags = ["gallery", "timeline", "math", "score", "syntaxhighlight"].map(|t| format!("<{t}[^>]*>.*?</{t}>"));
    Regex::new(&format!("(?is){}", tags.join("|"))).unwrap()
});
static PIPED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[[^\]|]*\|([^\]]*)\]\]").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]*)\]\]").unwrap());
static EXTERNAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(?:https?:)?//\S+(?:\s([^\]]*))?\]").unwrap());
static BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<br\s*/?>").unwrap());
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^(={2,6})\s*(.*?)\s*={2,6}\s*$").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]+").unwrap());
static SPACE_BEFORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r" +([,.;:!?)])").unwrap());
/// In an infobox value as HTML: reference marks and styles, which say nothing.
static HTML_NOISE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)<sup[^>]*class="[^"]*reference[^"]*"[^>]*>.*?</sup>|<style[^>]*>.*?</style>"#).unwrap());
/// Where an HTML value's lines or list items break.
static HTML_BREAK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<br\s*/?>|</?(?:li|ul|ol|p|div|center|tr|dd|dt|h[1-6])\b[^>]*>").unwrap());
static HTML_HEADING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:<(?:b|strong|i|u)(?:\s[^>]*)?>\s*)+([^<:]{1,40}?)\s*(?:</(?:b|strong|i|u)>\s*)+(<br\s*/?>|<ul|<div|<center|<p)")
        .unwrap()
});
/// A game's name over its own list, as zeldawiki.wiki groups a family.
static HTML_LIST_HEADING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<span[^>]*>\s*((?:[^<:]|</?(?:i|b|em)>){1,80}?)\s*</span>\s*(<ul)").unwrap());
static LINK_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<link\b[^>]*>").unwrap());
static HREF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)\bhref="([^"]+)""#).unwrap());
static ENTITY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#(x?)([0-9a-fA-F]+);").unwrap());

/// Infobox fields that aren't facts about anyone.
const NOT_FACTS: &[&str] =
    &["image", "imagecaption", "caption", "theme", "signature", "width", "size", "name", "title_style", "color", "colour", "box"];

/// Sections worth reading, by heading: what someone or somewhere is like,
/// not their whole plot history.
fn wanted(kind: &str, heading: &str) -> bool {
    let h = heading.to_lowercase();
    let words: &[&str] = if kind == "character" {
        &["appearance", "personality", "traits", "abilit", "skills", "powers", "description"]
    } else {
        &["description", "appearance", "layout", "geography", "features", "location", "structure", "grounds", "history", "overview"]
    };
    words.iter().any(|w| h.contains(w))
}

/// Remove `open`…`close` spans, nested ones included ("{{a|{{b}}}}").
/// Each span is passed to `keep`, which returns what to leave in its place.
fn spans(text: &str, open: &str, close: &str, mut keep: impl FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0;
    let mut start = 0;
    let mut i = 0;
    let bytes = text.as_bytes();
    while i < text.len() {
        if text[i..].starts_with(open) {
            if depth == 0 {
                start = i;
            }
            depth += 1;
            i += open.len();
        } else if depth > 0 && text[i..].starts_with(close) {
            depth -= 1;
            i += close.len();
            if depth == 0 {
                out.push_str(&keep(&text[start..i]));
            }
        } else {
            let len = utf8_len(bytes[i]);
            if depth == 0 {
                out.push_str(&text[i..i + len]);
            }
            i += len;
        }
    }
    out
}

fn utf8_len(b: u8) -> usize {
    match b {
        0..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    }
}

fn strip_tags(s: &str) -> String {
    TAG.replace_all(s, "").to_string()
}

/// Wiki markup as plain text: links as their words, templates, files and
/// formatting gone. Line breaks in a value become "; ".
fn inline(s: &str) -> String {
    let s = spans(s, "{{", "}}", |_| String::new());
    let s = spans(&s, "[[", "]]", |link| {
        let inner = &link[2..link.len() - 2];
        let lower = inner.trim_start().to_lowercase();
        let file = ["file:", "image:", "category:", "media:"].iter().any(|p| lower.starts_with(p));
        if file { String::new() } else { link.to_string() }
    });
    let s = PIPED.replace_all(&s, "$1");
    let s = LINK.replace_all(&s, "$1");
    let s = EXTERNAL.replace_all(&s, "$1");
    let s = BREAK.replace_all(&s, "; ");
    let s = strip_tags(&s).replace("'''", "").replace("''", "").replace("&nbsp;", " ").replace("&amp;", "&").replace("&ndash;", "–");
    let s = SPACES.replace_all(&s, " ");
    // A removed template or reference leaves a space before punctuation.
    let s = SPACE_BEFORE.replace_all(&s, "$1");
    // "a,<br>b" was a list on two lines: one separator, not two.
    let s = s.replace(",;", ";");
    s.trim().trim_matches(';').trim().to_string()
}

/// A template's name and parameters ("{{a|b|c=d}}" is ["a", "b", "c=d"]),
/// split at its own pipes, not ones inside links or templates.
fn params(template: &str) -> Vec<&str> {
    let body = &template[2..template.len() - 2];
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    for (i, b) in body.bytes().enumerate() {
        match b {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b'|' if depth == 0 => {
                out.push(&body[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&body[start..]);
    out
}

/// Words of a name worth matching on: "Severus Snape" is "severus", "snape".
fn name_words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| {
            w.chars().count() >= 3 && !matches!(w.as_str(), "the" | "and" | "old" | "young" | "professor" | "lord" | "lady" | "sir")
        })
        .collect()
}

/// Lines `name` says on the page: from dialogue templates, where each line
/// has its speaker ("{{Dialogue a-b-a|Snape|line|Dumbledore|line|line}}"),
/// and quote templates whose attribution starts with their name ("Severus
/// to Harry", not "Snape's temper, described by Ron").
fn spoken(text: &str, name: &str) -> Vec<String> {
    let names = name_words(name);
    // A speaker is them by full name, first name, or a lone name ("Snape");
    // never by a surname alone after another first name ("Beth March").
    let is_them = |who: &str| {
        let w = name_words(&inline(who));
        !w.is_empty() && (w.starts_with(&names) || w[0] == names[0] || (w.len() == 1 && names.contains(&w[0])))
    };
    let mut lines: Vec<String> = Vec::new();
    spans(text, "{{", "}}", |t| {
        let p = params(t);
        let template = p[0].trim().to_lowercase();
        if let Some(pattern) = template.strip_prefix("dialogue") {
            // The pattern names who speaks each line in turn; a speaker's
            // name comes before their first line.
            let mut speakers: Vec<(char, String)> = Vec::new();
            let mut at = 1;
            for letter in pattern.chars().filter(char::is_ascii_alphabetic) {
                let who = match speakers.iter().find(|(l, _)| *l == letter) {
                    Some((_, who)) => who.clone(),
                    None => {
                        let who = p.get(at).copied().unwrap_or_default().to_string();
                        at += 1;
                        speakers.push((letter, who.clone()));
                        who
                    }
                };
                if let Some(line) = p.get(at) {
                    if is_them(&who) {
                        lines.push(inline(line));
                    }
                    at += 1;
                }
            }
        } else if matches!(template.as_str(), "quote" | "cquote" | "quotation") && p.len() > 2 {
            // "Severus Snape to the class", "Severus, angry": by full or first
            // name, and not "Snape's temper, described by Ron".
            let by = inline(p[2]);
            let first = by.split_whitespace().next().unwrap_or_default();
            let w = name_words(&by);
            let theirs = !first.ends_with("'s") && !first.ends_with("’s") && !w.is_empty() && (w.starts_with(&names) || w[0] == names[0]);
            if theirs {
                lines.push(inline(p[1]));
            }
        }
        String::new()
    });
    let mut out: Vec<String> = Vec::new();
    for l in lines {
        let words = l.split_whitespace().count();
        if (3..=40).contains(&words) && !out.contains(&l) {
            out.push(l);
        }
    }
    out.truncate(6);
    out
}

/// Words that make a heading a group, not one person ("Weasley family").
pub(crate) const GROUPS: &[&str] = &[
    "family",
    "staff",
    "students",
    "members",
    "parents",
    "friends",
    "eaters",
    "children",
    "relatives",
    "pupils",
    "others",
    "allies",
    "enemies",
    "colleagues",
    "classmates",
    "siblings",
    "teachers",
    "house",
    "houses",
    "clan",
    "order",
    "team",
    "military",
    "warriors",
    "army",
    "club",
    "tribe",
    "council",
    "crew",
    "kingdom",
    "empire",
    "league",
];

/// The people a character's Relationships section has a part for, with
/// the opening of each: "Ron Weasley and Hermione Granger" is two people,
/// "Weasley family" none.
fn relations(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let heads: Vec<_> = HEADING.captures_iter(body).filter(|m| m[1].len() == 3).collect();
    for (i, m) in heads.iter().enumerate() {
        let heading = inline(&m[2]);
        let start = m.get(0).unwrap().end();
        let end = heads.get(i + 1).map_or(body.len(), |n| n.get(0).unwrap().start());
        let text: String = body[start..end]
            .split("\n\n")
            .map(|p| inline(&p.lines().collect::<Vec<_>>().join(" ")))
            .filter(|p| p.split_whitespace().count() > 5)
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(600)
            .collect();
        if text.is_empty() {
            continue;
        }
        for person in heading.split(" and ") {
            let person = person.trim();
            let words: Vec<&str> = person.split_whitespace().collect();
            let group = words.iter().any(|w| GROUPS.contains(&w.to_lowercase().as_str()));
            let possessive = person.contains("'s") || person.contains("’s");
            let named = words.last().is_some_and(|w| w.chars().next().is_some_and(char::is_uppercase));
            let one = !(words.len() == 1 && person.ends_with('s'));
            if !person.is_empty() && !group && !possessive && named && one && !person.to_lowercase().starts_with("the ") {
                out.push((person.to_string(), text.clone()));
            }
        }
        if out.len() >= 10 {
            break;
        }
    }
    out.truncate(10);
    out
}

/// Templates named "…box" that are not about the page's subject: links to
/// other pages, notices, quotes.
const NOT_INFOBOXES: &[&str] = &[
    "navbox",
    "mbox",
    "ambox",
    "cmbox",
    "ombox",
    "tmbox",
    "imbox",
    "quotebox",
    "userbox",
    "sidebox",
    "spoilerbox",
    "notebox",
    "talkbox",
    "successionbox",
    "startbox",
    "endbox",
    "scrollbox",
    "refbox",
    "resourcesbox",
    "tabs",
    "stats",
    "navigation",
];

/// The page's infobox, as (label, value) pairs worth keeping: the first
/// template whose name says "infobox", or else the first other box above
/// the first heading with a few fields of its own ("Npcbox" on
/// warcraft.wiki.gg, "Character" on Wookieepedia).
fn infobox(wikitext: &str) -> Vec<(String, String)> {
    let (mut named, mut boxed) = (None, None);
    let lead = wikitext.find("\n==").map_or(wikitext, |at| &wikitext[..at]);
    spans(wikitext, "{{", "}}", |t| {
        let name = t[2..].split(['|', '}']).next().unwrap_or_default().trim().to_lowercase().replace(['_', ' '], "");
        if named.is_none() && name.contains("infobox") {
            named = Some(t.to_string());
        } else if boxed.is_none()
            && lead.contains(t)
            && ["box", "character", "person", "npc"].iter().any(|n| name.ends_with(n) || name.ends_with(&format!("{n}template")))
            && !NOT_INFOBOXES.iter().any(|n| name.ends_with(n))
            && params(t).iter().skip(1).filter(|p| p.contains('=')).count() >= 3
        {
            boxed = Some(t.to_string());
        }
        String::new()
    });
    let Some(t) = named.or(boxed) else { return Vec::new() };
    params(&t)
        .into_iter()
        .skip(1)
        .filter_map(|f| f.split_once('='))
        .filter_map(|(k, v)| {
            let k = k.trim().to_lowercase().replace('_', " ");
            // A key with markup in it is a template that didn't split cleanly.
            let broken = k.contains(['{', '}', '[', '|', '<']) || k.chars().count() > 40;
            if NOT_FACTS.contains(&k.as_str()) || k.starts_with("image") || k.is_empty() || broken {
                return None;
            }
            // A list ("*a\n*b") reads as "a; b".
            let v =
                v.lines().map(|l| l.trim().trim_start_matches(['*', '#']).trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("; ");
            // Long enough for a whole family; facts are cut shorter later.
            let v: String = inline(&v).chars().take(1500).collect();
            (!v.is_empty()).then(|| {
                let mut label = k.chars();
                let label = label.next().map(|c| c.to_uppercase().chain(label).collect()).unwrap_or_default();
                (label, v)
            })
        })
        .take(30)
        .collect()
}

/// An infobox value as HTML, as plain text: its lines and list items as
/// "; ", a sub-heading joined to what it heads ("Formerly: Oscorp").
fn html_text(html: &str) -> String {
    let s = HTML_NOISE.replace_all(html, "");
    // "<b>Codenames</b><br>" heads what follows, as "Codenames:" would.
    let s = HTML_HEADING.replace_all(&s, "$1: $2");
    let s = HTML_LIST_HEADING.replace_all(&s, "$1: $2");
    let s = HTML_BREAK.replace_all(&s, "; ");
    let s = strip_tags(&s);
    let s = ENTITY.replace_all(&s, |c: &regex::Captures| {
        let n = if c[1].is_empty() { c[2].parse().ok() } else { u32::from_str_radix(&c[2], 16).ok() };
        n.and_then(char::from_u32).map(String::from).unwrap_or_default()
    });
    let s = s
        .replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    // Game of Thrones braces its names: "{Eddard Stark}".
    let s = s.replace(['{', '}'], "");
    let s = SPACES.replace_all(&s, " ");
    let s = SPACE_BEFORE.replace_all(&s, "$1");
    let mut out: Vec<String> = Vec::new();
    let mut heading = String::new();
    for part in s.split(['\n', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        if part.ends_with(':') {
            heading = format!("{heading}{part} ");
        } else {
            out.push(format!("{heading}{part}"));
            heading.clear();
        }
    }
    // A label ("Species:") is a heading with nothing under it.
    if !heading.trim().is_empty() {
        out.push(heading.trim().to_string());
    }
    out.join("; ")
}

/// The infobox the PortableInfobox extension (Fandom) keeps of a page, from
/// its "infoboxes" page property: the first box's fields, as (label, value),
/// in the order they show.
pub(crate) fn portable(raw: &str) -> Vec<(String, String)> {
    fn walk(v: &Value, out: &mut Vec<(String, String)>) {
        match v {
            Value::Array(xs) => xs.iter().for_each(|x| walk(x, out)),
            Value::Object(o) if o.get("type").and_then(Value::as_str) == Some("data") => {
                let d = o.get("data").unwrap_or(&Value::Null);
                let label = html_text(&s(d, "label"));
                let label = label.trim_end_matches(':').trim();
                let label = if label.is_empty() { s(d, "source").replace('_', " ") } else { label.to_string() };
                let value: String = html_text(&s(d, "value")).chars().take(1500).collect();
                let lower = label.to_lowercase();
                if !label.is_empty() && !value.is_empty() && !NOT_FACTS.contains(&lower.as_str()) {
                    let mut l = label.chars();
                    out.push((l.next().map(|c| c.to_uppercase().chain(l).collect()).unwrap_or_default(), value));
                }
            }
            Value::Object(o) => o.values().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let Ok(Value::Array(boxes)) = serde_json::from_str::<Value>(raw) else { return Vec::new() };
    // The first box that has fields: some pages open with an empty one.
    let mut out = Vec::new();
    for b in &boxes {
        walk(b, &mut out);
        if !out.is_empty() {
            break;
        }
    }
    out.truncate(30);
    out
}

/// What a page says, read.
pub struct Read {
    pub infobox: Vec<(String, String)>,
    pub prose: String,
    pub relations: Vec<(String, String)>,
    pub lines: Vec<String>,
}

/// Wikitext about `name` read for a `kind`: its infobox, its opening plus
/// the sections about what they're like as plain paragraphs, and for a
/// character the people in its Relationships section and the lines it
/// shows them saying.
pub fn read(wikitext: &str, kind: &str, name: &str) -> Read {
    let text = COMMENT.replace_all(wikitext, "");
    let text = REF.replace_all(&text, "");
    let text = BLOCK.replace_all(&text, "");
    let facts = infobox(&text);
    let character = kind == "character";
    let lines = if character { spoken(&text, name) } else { Vec::new() };
    let text = spans(&text, "{|", "|}", |_| String::new());
    // Split into the opening and level-two sections.
    let mut parts: Vec<(String, String)> = Vec::new();
    let mut last = 0;
    let mut heading = String::new();
    for m in HEADING.captures_iter(&text) {
        let whole = m.get(0).unwrap();
        if m[1].len() == 2 {
            parts.push((heading.clone(), text[last..whole.start()].to_string()));
            heading = inline(&m[2]);
            last = whole.end();
        }
    }
    parts.push((heading, text[last..].to_string()));
    let relations = parts
        .iter()
        .find(|(h, _)| character && h.to_lowercase().contains("relationship"))
        .map(|(_, body)| relations(body))
        .unwrap_or_default();
    let mut prose = String::new();
    for (i, (h, body)) in parts.iter().enumerate() {
        if i > 0 && !wanted(kind, h) {
            continue;
        }
        let body = HEADING.replace_all(body, "");
        let paragraphs: Vec<String> = body
            .split("\n\n")
            .map(|p| inline(&p.lines().map(|l| l.trim_start_matches(['*', '#', ':', ';', ' '])).collect::<Vec<_>>().join(" ")))
            .filter(|p| p.split_whitespace().count() > 3)
            .collect();
        let section: String = paragraphs.join("\n\n").chars().take(if i == 0 { 2200 } else { 1400 }).collect();
        if !section.is_empty() {
            if !prose.is_empty() {
                prose.push_str("\n\n");
            }
            prose.push_str(&section);
        }
        if prose.len() >= PROSE {
            break;
        }
    }
    Read { infobox: facts, prose: prose.chars().take(PROSE).collect(), relations, lines }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const PAGE: &str = r#"{{Spoiler|HM}}
{{Individual infobox
|theme = phoenix
|image = <gallery>
Snape.jpg|Film
</gallery>
|name = Severus Snape
|born = [[9 January]] [[1960]]<ref name="b">{{PM}}</ref><br/>[[Spinner's End]], [[Cokeworth]]
|eyes = Black
|family = *[[Tobias Snape]] (father)
*[[Eileen Prince|Eileen Snape]] (mother)
|signature = <!-- none -->
}}
'''Professor Severus Snape''' was an [[England|English]] [[Half-blood|half-blood]] wizard serving as [[Potions Master]] {{C|1981}}, then headmaster<ref>{{HBP|B|30}}</ref>.
[[File:Snape.png|thumb|A [[Potion|potion]] caption]]
He was a [[Death Eater]] who became a double agent.

==Biography==
Long plot history that should not be read at all, really.

==Physical appearance==
Snape had ''sallow'' skin, a large hooked nose, and greasy black hair.
{| class="wikitable"
|a table || should go
|}

==Personality and traits==
===Bitterness===
He was bitter and cruel to students, see [http://example.com this site].

==Relationships==
===Lily Evans===
{{Dialogue a-b-a|Severus Snape|Hide them all then. Keep her safe.|Albus Dumbledore|And what will you give me?|In return? Anything at all.|caption|DH}}
{{Dialogue a-b|Tobias Snape|Get out of my sight, boy.|Severus Snape|Yes, father. Always.}}
Snape's friendship with [[Lily Potter (I)|Lily Evans]] was the only thing that truly brought joy to his life.
===Ron Weasley and Hermione Granger===
Snape treated both of them with open contempt in every single class.
===Weasley family===
He disliked the whole family for many long years.
===Jacob's sibling===
He resented being invited to a party by this student.
{{Quote|Turn to page three hundred and ninety-four.|Severus Snape to the class|PoA}}
{{Quote|Don't push it. I've heard Snape can turn very nasty.|Snape's temper described by Ron Weasley|PS}}
"#;

    #[test]
    fn a_page_reads_as_infobox_facts_and_the_sections_that_say_what_they_are_like() {
        let r = read(PAGE, "character", "Severus Snape");
        let (facts, prose) = (r.infobox, r.prose);
        assert_eq!(
            facts,
            [
                ("Born".into(), "9 January 1960; Spinner's End, Cokeworth".into()),
                ("Eyes".into(), "Black".into()),
                ("Family".into(), "Tobias Snape (father); Eileen Snape (mother)".into()),
            ]
        );
        assert_eq!(
            prose,
            "Professor Severus Snape was an English half-blood wizard serving as Potions Master, then headmaster. He was a Death Eater who became a double agent.\n\n\
             Snape had sallow skin, a large hooked nose, and greasy black hair.\n\n\
             He was bitter and cruel to students, see this site."
        );
    }

    #[test]
    fn a_character_page_gives_their_people_and_their_lines() {
        let r = read(PAGE, "character", "Severus Snape");
        let people: Vec<&str> = r.relations.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(people, ["Lily Evans", "Ron Weasley", "Hermione Granger"], "no family, no one's sibling");
        assert!(r.relations[0].1.starts_with("Snape's friendship with Lily Evans was the only thing"));
        assert_eq!(
            r.lines,
            [
                "Hide them all then. Keep her safe.",
                "In return? Anything at all.",
                "Yes, father. Always.",
                "Turn to page three hundred and ninety-four."
            ],
            "his lines in the dialogue and his own quote; not Dumbledore's, not his father's (same surname), not Ron's about him"
        );
        assert!(read(PAGE, "location", "Hogwarts").relations.is_empty());
    }

    #[test]
    fn a_page_read_once_is_kept_for_the_next_time() {
        let read = |title: &str| Cached {
            page: Page { title: title.into(), url: String::new(), infobox: vec![], prose: String::new(), relations: vec![], lines: vec![] },
            said: Default::default(),
            related: Default::default(),
        };
        assert_eq!(
            Cache::key("https://Witcher.fandom.com/", "Geralt_of_Rivia", "character", "m", ""),
            Cache::key("witcher.fandom.com", "geralt of rivia ", "character", "m", ""),
            "the same page however it's typed"
        );
        let key = |t: &str| Cache::key("w", t, "character", "m", "");
        assert_ne!(key("A"), Cache::key("w", "A", "character", "other model", ""));
        assert_ne!(key("A"), Cache::key("w", "A", "location", "m", ""));

        let cache = Cache::default();
        assert!(cache.get(&key("A")).is_none());
        cache.put(key("A"), read("A"));
        assert_eq!(cache.get(&key("A")).unwrap().page.title, "A");

        // Full, the page used longest ago goes first.
        for i in 1..KEPT {
            cache.put(key(&i.to_string()), read(&i.to_string()));
        }
        cache.get(&key("A"));
        cache.put(key("new"), read("new"));
        assert!(cache.get(&key("A")).is_some(), "used just now, so kept");
        assert!(cache.get(&key("1")).is_none(), "the oldest unused goes");
        assert_eq!(cache.0.lock().unwrap().len(), KEPT);
    }

    #[test]
    fn a_wiki_names_its_own_api_in_its_head() {
        let root = Url::parse("https://stardewvalleywiki.com/").unwrap();
        let api = |html: &str| named_api(&root, html).map(|u| u.to_string());
        let link = r#"<link rel="EditURI" type="application/rsd+xml" href="//stardewvalleywiki.com/mediawiki/api.php?action=rsd">"#;
        assert_eq!(api(link).as_deref(), Some("https://stardewvalleywiki.com/mediawiki/api.php"));
        assert_eq!(
            api(r#"<link href="/mw/api.php?action=rsd" rel="EditURI">"#).as_deref(),
            Some("https://stardewvalleywiki.com/mw/api.php")
        );
        assert_eq!(api("<html><head></head></html>"), None);
        assert_eq!(api(r#"<link rel="EditURI" href="/xmlrpc.php?rsd">"#), None, "not MediaWiki");
    }

    #[test]
    fn a_wiki_is_found_by_host_site_or_api_address() {
        let urls = |w: &str| endpoints(w).unwrap().iter().map(Url::to_string).collect::<Vec<_>>();
        assert_eq!(urls("harrypotter.fandom.com"), ["https://harrypotter.fandom.com/api.php", "https://harrypotter.fandom.com/w/api.php"]);
        assert_eq!(urls("https://en.wikipedia.org/w/api.php"), ["https://en.wikipedia.org/w/api.php"]);
        assert_eq!(urls("http://127.0.0.1:9/wiki/"), ["http://127.0.0.1:9/wiki/api.php", "http://127.0.0.1:9/wiki/w/api.php"]);
        assert!(
            endpoints("").is_err() && endpoints("ftp://x").is_err() && endpoints("https://").is_err() && endpoints("not a host").is_err()
        );
    }

    /// warcraft.wiki.gg's character box, shortened.
    pub(crate) const NPCBOX: &str = r#"{{Distinguish|Arathor}}
{{Npcbox
| name = Arator Windrunner
| image = Arator.png
| titles = the Redeemer,<br> Son of Alleria<ref name="a"/>
| gender = Male
| occupation = Champion of the Silver Hand
| relatives = [[Alleria Windrunner|Alleria]] (mother)<br>[[Turalyon]] (father)<br>[[Sylvanas Windrunner|Sylvanas]] and [[Vereesa Windrunner|Vereesa]] (aunts)<br>[[Giramar]], [[Galadin]] (cousins)<br>[[Khadgar]] ("uncle")
| mentors = [[Lord Grayson Shadowbreaker]],<br>[[Lor'themar Theron]]
}}
{{QuoteWiki|I am not half anything. I am complete.|Arator Windrunner}}

'''Arator Windrunner''' is the son of [[Alleria Windrunner]] and [[Turalyon]].

{{Navbox Windrunners|a=1|b=2|c=3}}
"#;

    #[test]
    fn a_box_not_named_infobox_is_read_as_one() {
        let labels = |w: &str| read(w, "character", "Arator Windrunner").infobox.into_iter().map(|(k, _)| k).collect::<Vec<_>>();
        assert_eq!(labels(NPCBOX), ["Titles", "Gender", "Occupation", "Relatives", "Mentors"]);
        let r = read(NPCBOX, "character", "Arator Windrunner");
        assert_eq!(
            r.infobox[3].1,
            "Alleria (mother); Turalyon (father); Sylvanas and Vereesa (aunts); Giramar, Galadin (cousins); Khadgar (\"uncle\")"
        );
        // A box of links to other pages, or a notice, isn't the subject's.
        assert!(labels("{{Navbox Windrunners|a=1|b=2|c=3}}").is_empty());
        assert!(labels("{{Ambox|type=x|text=y|date=z}}").is_empty());
        // An infobox by name wins over an earlier box.
        assert_eq!(labels("{{Charbox|a=1|b=2|c=3}}{{Infobox person|born=1990}}"), ["Born"]);
        // Wookieepedia's "Character" is one; a succession box, or a box
        // below the opening, is not.
        assert_eq!(labels("{{Character|homeworld=Alderaan|species=Human|gender=Female}}\nText."), ["Homeworld", "Species", "Gender"]);
        assert!(labels("Text.\n{{Succession box|title=King|years=1|before=A|after=B}}").is_empty());
        assert!(labels("Text.\n== Later ==\n{{Charbox|a=1|b=2|c=3}}").is_empty());
        // A key a template mangled is dropped, not shown.
        assert_eq!(labels("{{Npc infobox|type=Town|{{item|cap}} {{note|x}}=yes}}"), ["Type"]);
    }

    /// A Fandom "infoboxes" page property, as the parse API gives it: the
    /// shapes the popular wikis use, shortened.
    pub(crate) const PORTABLE: &str = r##"[
      {"data": [{"type": "title", "data": {"value": "Nobody"}}]},
      {"data": [
        {"type": "title", "data": {"value": "Leia Organa", "source": "name"}},
        {"type": "image", "data": [{"url": "x.png", "caption": "35 ABY"}]},
        {"type": "panel", "data": {"value": [{"type": "section", "data": {"label": "2387", "value": [
          {"type": "data", "data": {"label": "Species:", "value": "<a href=\"/wiki/Human\">Human</a><sup id=\"r1\" class=\"reference\"><a href=\"#c\">&#91;5&#93;</a></sup>", "source": null}}
        ]}}]}},
        {"type": "data", "data": {"label": "Parent(s)", "source": "parents", "value": "<ul><li><a href=\"/wiki/Anakin\">Anakin Skywalker</a></li><li>Bail Organa <small>(adoptive father)</small></li></ul>"}},
        {"type": "data", "data": {"label": "Father", "source": "Father", "value": "{<a href=\"/wiki/R\">Rhaegar Targaryen</a>} <small>(biological)</small><br>{<a href=\"/wiki/E\">Eddard Stark</a>} <small>(adoptive)</small>"}},
        {"type": "data", "data": {"label": "<b>Aliases</b>", "source": "aliases", "value": "Tony Stark<div style=\"clear:both\"></div><u><b>Codenames</b></u><br>Iron Man<br>The Mechanic"}},
        {"type": "data", "data": {"label": "Family", "source": "family", "value": "<style>.x{color:red}</style><ul><li><span class=\"game-text\"><i>Ocarina of Time</i></span><ul><li>King of Hyrule <small>(father)</small></li></ul></li></ul>"}},
        {"type": "data", "data": {"label": "Relatives", "source": "relatives", "value": "<b>Parents:</b> Homer Simpson and Marge Simpson<br><b>Formerly:</b><br>Amber Simpson (stepmother)"}},
        {"type": "data", "data": {"label": "Image", "value": "a.png"}},
        {"type": "data", "data": {"label": null, "value": null}}
      ]}
    ]"##;

    #[test]
    fn a_fandom_infobox_is_read_from_the_page_property() {
        let got = portable(PORTABLE);
        let want = [
            ("Species", "Human"),
            ("Parent(s)", "Anakin Skywalker; Bail Organa (adoptive father)"),
            ("Father", "Rhaegar Targaryen (biological); Eddard Stark (adoptive)"),
            ("Aliases", "Tony Stark; Codenames: Iron Man; The Mechanic"),
            ("Family", "Ocarina of Time: King of Hyrule (father)"),
            ("Relatives", "Parents: Homer Simpson and Marge Simpson; Formerly: Amber Simpson (stepmother)"),
        ];
        assert_eq!(got, want.map(|(k, v)| (k.to_string(), v.to_string())), "the first box with fields, labels as shown");
        assert!(portable("").is_empty() && portable("not json").is_empty() && portable("[]").is_empty());
    }
}
