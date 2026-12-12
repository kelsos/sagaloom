//! Taking a model's proposed structure without losing a word of prose. A
//! written chapter keeps its id, and with it its .md file: it takes the place
//! of the planned chapter with the same title, or goes at the end of the last
//! act when the new plan has no place for it.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use super::{Bible, Chapter, Lore};
use crate::json::{or, s};
use crate::model::answers::{Planned, PlannedAct};

/// "3. ", "Chapter 3: " or "Chapter IV – " in front of a title, as models
/// tend to write them after being shown a numbered list. Roman numerals only after
/// "Chapter", so a title like "I: A Memoir" stays as it is.
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:chapter\s+(?:\d+|[ivxlc]+)|\d+)\s*[-–—.:)]\s*").unwrap());

/// A title without the number a model put in front of it.
pub fn clean_title(title: &str) -> String {
    let title = title.trim();
    or(NUMBERED.replace(title, "").trim(), "Untitled").to_string()
}

/// How titles and names are compared: case and outer spaces don't count.
fn key(s: &str) -> String {
    s.trim().to_lowercase()
}

/// Stored acts from the model's `[{title}]`: `act-1`, `act-2`… each titled
/// "Act N", with the model's name for it as the subtitle. Four unnamed acts
/// when the model gave none. Outline normalisation adds the colours.
pub fn acts_from(planned: &[PlannedAct]) -> Vec<Value> {
    let count = if planned.is_empty() { 4 } else { planned.len() };
    (1..=count)
        .map(|n| {
            let named = planned.get(n - 1).map(|a| a.title.clone()).unwrap_or_default();
            json!({ "id": format!("act-{n}"), "title": format!("Act {n}"), "subtitle": named })
        })
        .collect()
}

/// The chapters of a new plan, with every chapter in `written` (ids of
/// chapters with prose) carried over. Returns the chapters and how many
/// written ones they hold.
pub fn preserve_prose(current: &[Chapter], written: &HashSet<String>, acts: &[Value], planned: &[Planned]) -> (Vec<Chapter>, usize) {
    let act_id = |n: Option<u64>| {
        let place = n.map_or(1, |n| n.max(1) as usize).min(acts.len());
        s(&acts[place - 1], "id")
    };
    // Written chapters still looking for their place in the plan.
    let mut unplaced: Vec<&Chapter> = current.iter().filter(|c| written.contains(&c.id)).collect();
    let carried = unplaced.len();

    let mut chapters: Vec<Chapter> = planned
        .iter()
        .map(|p| {
            let title = clean_title(&p.title);
            // The written chapter keeps its id, title and anything else of
            // its own (summarizedWords, extras); the plan supplies the rest.
            let mut chapter = match unplaced.iter().position(|w| key(&w.title) == key(&title)) {
                Some(at) => unplaced.remove(at).clone(),
                None => Chapter { title, ..Chapter::default() },
            };
            chapter.summary = p.summary.clone();
            chapter.beats = p.beats.clone();
            chapter.act_id = act_id(p.act);
            chapter.art = p.art.clone();
            chapter
        })
        .collect();

    let last_act = acts.last().map(|a| s(a, "id")).unwrap_or_default();
    chapters.extend(unplaced.into_iter().map(|w| Chapter { act_id: last_act.clone(), ..w.clone() }));
    // A new plan is laid out on the map afresh.
    for c in &mut chapters {
        (c.x, c.y) = (None, None);
    }
    (chapters, carried)
}

/// The author's entries, then any generated ones with a name not already
/// there. The author's entries are never changed.
fn merge_by_name<T: Clone>(existing: &[T], generated: &[T], name: impl Fn(&T) -> String) -> Vec<T> {
    let mut names: HashSet<String> = existing.iter().map(|e| key(&name(e))).collect();
    let fresh = generated.iter().filter(|g| {
        let name = key(&name(g));
        !name.is_empty() && names.insert(name)
    });
    existing.iter().chain(fresh).cloned().collect()
}

/// Fold a generated bible into the author's: lists are unioned, and the
/// author's tone, style guide and refrain win over the model's.
pub fn merge_bible(bible: &Bible, generated: &Bible) -> Bible {
    let lore_name = |l: &Lore| l.entry().map(|e| e.name.clone()).unwrap_or_default();
    let mut out = Bible {
        characters: merge_by_name(&bible.characters, &generated.characters, |e| e.name.clone()),
        locations: merge_by_name(&bible.locations, &generated.locations, |e| e.name.clone()),
        lore: merge_by_name(&bible.lore, &generated.lore, lore_name),
        ..bible.clone()
    };
    for t in &generated.themes {
        if !out.themes.contains(t) {
            out.themes.push(t.clone());
        }
    }
    for (mine, theirs) in
        [(&mut out.tone, &generated.tone), (&mut out.style_guide, &generated.style_guide), (&mut out.refrain, &generated.refrain)]
    {
        if mine.trim().is_empty() {
            *mine = theirs.clone();
        }
    }
    out
}

/// A UTF-16 offset (what a browser textarea reports) as a byte index.
pub fn byte_index(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (i, c) in text.char_indices() {
        if units >= utf16 {
            return i;
        }
        units += c.len_utf16();
    }
    text.len()
}

/// Paragraphs in prose: blocks separated by blank lines, as the Pages view
/// and the EPUB count them. Art is anchored to a paragraph by this count.
pub fn paragraph_count(text: &str) -> usize {
    text.replace("\r\n", "\n").split("\n\n").filter(|b| !b.trim().is_empty()).count()
}

pub fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets_map_to_bytes() {
        let t = "é😀ab";
        assert_eq!(byte_index(t, 0), 0);
        assert_eq!(byte_index(t, 1), 2);
        assert_eq!(byte_index(t, 3), 6, "an emoji is two UTF-16 units");
        assert_eq!(byte_index(t, 99), t.len());
    }

    #[test]
    fn titles_are_cleaned() {
        assert_eq!(clean_title("3. Little Women"), "Little Women");
        assert_eq!(clean_title("Chapter 12: Ash"), "Ash");
        assert_eq!(clean_title("1984"), "1984");
        assert_eq!(clean_title("Chapter IV – The Laurence Boy"), "The Laurence Boy");
        assert_eq!(clean_title("I: A Memoir"), "I: A Memoir");
        assert_eq!(clean_title("  7) Beth  "), "Beth");
        assert_eq!(clean_title(""), "Untitled");
    }

    fn chapters(v: Value) -> Vec<Chapter> {
        v.as_array().unwrap().iter().map(Chapter::read).collect()
    }

    fn plan(v: Value) -> Vec<Planned> {
        serde_json::from_value(v).unwrap()
    }

    fn acts(v: Value) -> Vec<PlannedAct> {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn written_chapters_survive_a_new_structure() {
        let current = chapters(json!([
            { "id": "ch-a", "title": "Playing Pilgrims", "summarizedWords": 300, "mood": "warm" },
            { "id": "ch-b", "title": "Lost Garret" },
            { "id": "ch-c", "title": "Unwritten" },
        ]));
        let written: HashSet<String> = ["ch-a".into(), "ch-b".into()].into();
        let acts = acts_from(&acts(json!([{ "title": "One" }, { "title": "Two" }])));
        let raw = plan(json!([{ "title": "1. playing pilgrims", "summary": "new", "act": 2 }, { "title": "Fresh" }]));
        let (next, kept) = preserve_prose(&current, &written, &acts, &raw);
        assert_eq!(kept, 2);
        assert_eq!(next[0].id, "ch-a");
        assert_eq!(next[0].title, "Playing Pilgrims", "keeps the author's title");
        assert_eq!(next[0].summary, "new");
        assert_eq!(next[0].summarized_words.as_u64(), Some(300));
        assert_eq!(next[0].rest["mood"], "warm", "keeps fields this build doesn't know");
        assert_eq!(next[0].act_id, "act-2");
        assert_eq!(next[1].id, "", "a new chapter gets its id when the outline is stored");
        assert_eq!(next[1].title, "Fresh");
        assert_eq!(next[2].id, "ch-b", "appended");
        assert_eq!(next[2].act_id, "act-2");
    }

    #[test]
    fn acts_are_numbered_and_named() {
        let acts = acts_from(&acts(json!([{ "title": "Spring" }, {}])));
        assert_eq!(
            acts,
            vec![
                json!({ "id": "act-1", "title": "Act 1", "subtitle": "Spring" }),
                json!({ "id": "act-2", "title": "Act 2", "subtitle": "" }),
            ]
        );
        assert_eq!(acts_from(&[]).len(), 4);
    }

    #[test]
    fn two_written_chapters_with_one_title_both_survive() {
        let current = chapters(json!([{ "id": "ch-a", "title": "Rain" }, { "id": "ch-b", "title": "rain" }]));
        let written: HashSet<String> = ["ch-a".into(), "ch-b".into()].into();
        let acts = acts_from(&[]);
        let (next, kept) = preserve_prose(&current, &written, &acts, &plan(json!([{ "title": "Rain", "act": 99 }])));
        assert_eq!(kept, 2);
        assert_eq!((next[0].id.as_str(), next[0].act_id.as_str()), ("ch-a", "act-4"));
        assert_eq!(next[1].id, "ch-b");
    }

    #[test]
    fn bible_merge_keeps_author_edits() {
        let bible = json!({ "characters": [{ "name": "Jo", "description": "mine" }], "tone": "wry", "themes": ["truth"] });
        let generated = json!({ "characters": [{ "name": "jo" }, { "name": "Beth" }], "tone": "grim", "styleGuide": "spare", "themes": ["truth", "family"] });
        let m = merge_bible(&Bible::read(&bible), &Bible::read(&generated)).to_value();
        assert_eq!(m["characters"].as_array().unwrap().len(), 2);
        assert_eq!(m["characters"][0]["description"], "mine");
        assert_eq!(m["tone"], "wry");
        assert_eq!(m["styleGuide"], "spare");
        assert_eq!(m["themes"], json!(["truth", "family"]));
    }
}
