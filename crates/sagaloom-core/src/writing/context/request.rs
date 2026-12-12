//! What a writing request is made of: the action, the chapter's plan, its threads and arcs, and what the editor sends.

use super::*;

/// What a request asks the model to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Action {
    /// Write on from the cursor.
    #[default]
    Continue,
    /// Rewrite the selected passage.
    Rewrite,
    /// Give the passage more room.
    Expand,
    /// Revise the passage to the author's notes.
    Revise,
    /// Three versions of the passage to choose from.
    Variants,
    /// A passage of description at the cursor.
    Describe,
    /// Three directions the story could take from here.
    WhatIf,
    /// Anything else: the author's direction is the whole task.
    Other,
}

impl Action {
    pub fn parse(name: &str) -> Self {
        match name {
            "continue" => Self::Continue,
            "rewrite" => Self::Rewrite,
            "expand" => Self::Expand,
            "revise" => Self::Revise,
            "variants" => Self::Variants,
            "describe" => Self::Describe,
            "whatif" => Self::WhatIf,
            _ => Self::Other,
        }
    }

    /// Whether the answer replaces a passage, fitting between the text on
    /// either side of it.
    pub fn splices(self) -> bool {
        matches!(self, Self::Rewrite | Self::Expand | Self::Revise | Self::Variants)
    }
}

/// What a chapter does with one plot thread (see [`chapter_threads`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThreadStep {
    pub name: String,
    /// "setup", "payoff", or anything else for moving it on.
    pub role: String,
    pub note: String,
    /// Titles of the earlier chapters the thread ran through.
    pub earlier: Vec<String>,
}

/// Where a character stands by the end of a chapter (see [`chapter_arcs`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArcStep {
    pub name: String,
    pub stands: String,
}

/// The plan of the chapter being written.
#[derive(Debug, Clone, Default)]
pub struct ChapterPlan {
    pub title: String,
    pub summary: String,
    pub beats: Vec<String>,
    /// For a picture book: what the spread's picture shows.
    pub art: String,
    pub pov: String,
    pub when: String,
    pub threads: Vec<ThreadStep>,
    pub arcs: Vec<ArcStep>,
}

/// What the editor sends with a generation: the rest is read from the book.
/// Offsets are UTF-16, as the editor counts them.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct WriteBody {
    #[serde(default, deserialize_with = "lenient::string")]
    pub model: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub chapter_id: String,
    #[serde(default, deserialize_with = "lenient::string")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub action: String,
    #[serde(default, deserialize_with = "lenient::some_number")]
    #[cfg_attr(test, ts(as = "Option<f64>", optional))]
    pub start: Option<serde_json::Number>,
    #[serde(default, deserialize_with = "lenient::some_number")]
    #[cfg_attr(test, ts(as = "Option<f64>", optional))]
    pub end: Option<serde_json::Number>,
    #[serde(default, deserialize_with = "lenient::string")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub instruction: String,
    #[serde(default, deserialize_with = "lenient::string")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub notes: String,
    /// The suggestion being redone, so the next one differs from it.
    #[serde(default, deserialize_with = "lenient::string")]
    #[cfg_attr(test, ts(as = "Option<Option<String>>", optional))]
    pub previous_attempt: String,
}

/// Everything a writing request is built from. `meta` and `bible` are the
/// book's own documents, already focused for the scene (see
/// [`crate::writing::relevance`]); `recaps` are those of the chapters before this
/// one (see [`crate::writing::memory`]).
#[derive(Debug, Clone, Default)]
pub struct WriteRequest {
    pub meta: Meta,
    pub bible: Bible,
    pub action: Action,
    pub chapter: Option<ChapterPlan>,
    /// The chapter's text before the cursor or passage.
    pub prior: String,
    /// The passage being rewritten, revised or expanded.
    pub selection: String,
    /// The chapter's text after the passage.
    pub following: String,
    /// The author's direction for this request.
    pub instruction: String,
    /// The author's notes on a revision.
    pub notes: String,
    /// The last revision the notes answer.
    pub previous_attempt: String,
    pub recaps: Vec<Recap>,
    /// Recaps of whole acts, told in place of their chapters when room is short.
    pub acts: Vec<memory::ActRecap>,
    /// The chapter's own stretch recaps, for what lies before the prose sent.
    pub chapter_parts: Vec<memory::PartRecap>,
    /// Passages of earlier chapters the scene calls back to, best first
    /// (see [`memory::recall`]).
    pub passages: Vec<memory::Passage>,
}

#[cfg(test)]
impl WriteRequest {
    /// For tests, a request from its JSON shape: `{meta, bible, action, chapter,
    /// priorText, selection, followingText, instruction, notes,
    /// previousAttempt, recaps}`, any of them missing.
    pub fn from_json(v: &Value) -> Self {
        use crate::json::{arr_ref, s, strings};
        let chapter = v.get("chapter").filter(|c| c.is_object()).map(|c| ChapterPlan {
            title: s(c, "title"),
            summary: s(c, "summary"),
            beats: strings(c, "beats"),
            art: s(c, "art"),
            pov: s(c, "pov"),
            when: s(c, "when"),
            threads: arr_ref(c, "threads")
                .iter()
                .map(|t| ThreadStep { name: s(t, "name"), role: s(t, "role"), note: s(t, "note"), earlier: strings(t, "earlier") })
                .collect(),
            arcs: arr_ref(c, "arcs").iter().map(|a| ArcStep { name: s(a, "name"), stands: s(a, "stands") }).collect(),
        });
        Self {
            meta: Meta::read(v.get("meta").unwrap_or(&Value::Null)),
            bible: Bible::read(&v["bible"]),
            action: Action::parse(&s(v, "action")),
            chapter,
            prior: s(v, "priorText"),
            selection: s(v, "selection"),
            following: s(v, "followingText"),
            instruction: s(v, "instruction"),
            notes: s(v, "notes"),
            previous_attempt: s(v, "previousAttempt"),
            recaps: arr_ref(v, "recaps").iter().map(|r| Recap { title: s(r, "title"), text: s(r, "text"), act: s(r, "act") }).collect(),
            acts: arr_ref(v, "acts")
                .iter()
                .map(|a| memory::ActRecap {
                    id: s(a, "id"),
                    title: s(a, "title"),
                    text: s(a, "text"),
                    chapters: a["chapters"].as_u64().unwrap_or(0) as usize,
                })
                .collect(),
            chapter_parts: arr_ref(v, "chapterParts")
                .iter()
                .map(|p| memory::PartRecap { print: s(p, "print"), recap: s(p, "recap") })
                .collect(),
            passages: arr_ref(v, "passages").iter().map(|p| memory::Passage { chapter: s(p, "chapter"), text: s(p, "text") }).collect(),
        }
    }
}

/// The plot threads a chapter carries, each with what to do with it here.
pub(super) fn threads_line(threads: &[ThreadStep]) -> String {
    let lines: Vec<String> = threads
        .iter()
        .filter(|t| !t.name.trim().is_empty())
        .map(|t| {
            let earlier = t.earlier.iter().map(|e| format!("“{e}”")).collect::<Vec<_>>().join(", ");
            let earlier = if earlier.is_empty() { String::new() } else { format!(" (earlier in {earlier})") };
            let what = match t.role.as_str() {
                "setup" => "plant it here, clearly enough that a reader will remember it".to_string(),
                "payoff" => format!("pay it off: resolve it here{earlier}"),
                _ => format!("move it on{earlier}"),
            };
            let note = if t.note.trim().is_empty() { String::new() } else { format!(" {}", t.note.trim()) };
            format!("- {}: {what}.{note}", t.name.trim())
        })
        .collect();
    if lines.is_empty() { String::new() } else { format!("\nPlot threads in this chapter:\n{}", lines.join("\n")) }
}

/// The threads (from the bible) that `chapter` touches, for its block in a
/// prompt: each with its role here, its note, and the titles of the earlier
/// chapters it ran through.
pub fn chapter_threads(bible: &Bible, outline: &Outline, chapter: &str) -> Vec<ThreadStep> {
    let before = outline.before(chapter);
    bible
        .threads
        .iter()
        .filter_map(|t| {
            let role = t.role(chapter)?;
            let earlier = before.iter().filter(|c| t.role(&c.id).is_some()).map(|c| c.title.clone()).collect();
            Some(ThreadStep { name: t.name.clone(), note: t.note.clone(), role: role.to_string(), earlier })
        })
        .collect()
}

/// Where each character with an arc step for `chapter` stands by its end,
/// for the chapter's block in a prompt.
pub fn chapter_arcs(bible: &Bible, chapter: &str) -> Vec<ArcStep> {
    bible
        .characters
        .iter()
        .filter_map(|c| {
            let stands = c.arc_step(chapter).trim();
            (!stands.is_empty() && !c.name.trim().is_empty())
                .then(|| ArcStep { name: c.name.trim().to_string(), stands: stands.to_string() })
        })
        .collect()
}

pub(super) fn arcs_line(arcs: &[ArcStep]) -> String {
    let lines: Vec<String> = arcs.iter().map(|a| format!("- {}: {}", a.name, a.stands)).collect();
    if lines.is_empty() { String::new() } else { format!("\nWhere characters stand by the end of it:\n{}", lines.join("\n")) }
}
