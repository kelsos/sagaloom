//! Which parts of the story bible a scene needs. Sending every character to
//! every request wastes a small model's context on people who aren't there,
//! so a generation gets the characters and places the scene names (by name,
//! alias or first name), the ones the author pinned, and the protagonists.
//! Lore, themes, tone and style always go. A small bible goes whole.
//!
//! Except for characters who haven't come into the story yet: someone the
//! outline first brings in at chapter three stays out of chapter one, small
//! bible, protagonist or pinned, unless the scene itself names them.

use std::collections::{HashMap, HashSet};

use crate::domain::{Bible, Chapter, Entry, Lore, NotYet, Outline, TimelineEvent};

/// A bible this small is sent whole: filtering it saves nothing.
const SMALL: usize = 8;

/// Leading words that aren't a name on their own ("the Garret", "Aunt March").
const NOT_A_NAME: &[&str] = &[
    "the", "old", "young", "little", "big", "mr", "mrs", "ms", "dr", "sir", "lady", "lord", "king", "queen", "saint", "st", "captain",
    "aunt", "uncle",
];

/// Two-letter words prose uses all the time. A first name like these ("An
/// Nguyen") would match every "an", so it doesn't count on its own.
const SHORT_WORDS: &[&str] = &[
    "a", "am", "an", "as", "at", "be", "by", "do", "go", "he", "hi", "if", "in", "is", "it", "me", "my", "no", "of", "oh", "ok", "on",
    "or", "so", "to", "up", "us", "we",
];

/// Whether a word of a name can stand for the whole in prose: three letters
/// or more, or two that aren't an everyday word ("Jo", "Ed", "Li").
pub(crate) fn names_alone(word: &str) -> bool {
    let n = word.chars().count();
    n >= 3 || (n == 2 && !SHORT_WORDS.contains(&word.to_lowercase().as_str()))
}

pub struct Focused {
    /// The bible to send.
    pub bible: Bible,
    /// Names of the characters and locations in it.
    pub used: Vec<String>,
    /// How many characters and locations the whole bible has.
    pub total: usize,
}

/// Whether `needle` appears in `hay` as whole words. Both lower case.
fn mentions(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    hay.match_indices(needle).any(|(i, m)| edge(hay[..i].chars().next_back()) && edge(hay[i + m.len()..].chars().next()))
}

/// The words that identify an entry in prose: its name, its aliases, and a
/// multi-word name's first word ("Jo" for "Jo March"), or, after a
/// title, the rest ("Laurence" for "Old Laurence").
pub(crate) fn terms(e: &Entry) -> Vec<String> {
    let name = e.name.trim().to_lowercase();
    let mut out: Vec<String> = e.aliases.iter().map(|a| a.trim().to_lowercase()).filter(|a| !a.is_empty()).collect();
    if let Some((first, rest)) = name.split_once(char::is_whitespace) {
        let first = first.trim_matches(|c: char| !c.is_alphanumeric());
        if NOT_A_NAME.contains(&first) {
            out.push(rest.trim().to_string());
        } else if names_alone(first) {
            out.push(first.to_string());
        }
    }
    out.push(name);
    out
}

/// What prose may call an entry: its [`terms`], and a person's surname
/// ("Snape" for "Severus Snape"). Loose (two Bhaers share one), so only for
/// spotting who a scene mentions, never for deciding who a fact is about.
fn in_prose(e: &Entry) -> Vec<String> {
    let mut out = terms(e);
    let name = e.name.trim().to_lowercase();
    if let Some((_, last)) = name.rsplit_once(char::is_whitespace) {
        let last = last.trim_matches(|c: char| !c.is_alphanumeric());
        if names_alone(last) && !NOT_A_NAME.contains(&last) && !out.iter().any(|t| t == last) {
            out.push(last.to_string());
        }
    }
    out
}

/// What the outline plans for a chapter: its title, summary, beats and
/// point of view, lower case.
fn plan_of(c: &Chapter) -> String {
    [c.title.as_str(), &c.summary, &c.beats.join("\n"), &c.pov].join("\n").to_lowercase()
}

/// Where a character comes into the story, as a position in the outline:
/// the chapter set as their entrance (`enters`), or else the first whose
/// plan names them. None when neither says, and then nothing holds them back.
pub fn entrance(e: &Entry, outline: &Outline) -> Option<usize> {
    let chapters = &outline.chapters;
    if let Some(i) = chapters.iter().position(|c| !e.enters.is_empty() && c.id == e.enters) {
        return Some(i);
    }
    let terms = in_prose(e);
    chapters.iter().position(|c| {
        let plan = plan_of(c);
        terms.iter().any(|t| mentions(&plan, t))
    })
}

/// The people `text` names among those not in the story yet.
pub fn named_ahead<'a>(not_yet: &'a [NotYet], text: &str) -> Vec<&'a NotYet> {
    let text = text.to_lowercase();
    not_yet.iter().filter(|n| n.terms.iter().any(|t| mentions(&text, t))).collect()
}

fn wanted(e: &Entry, scene: &str) -> bool {
    e.always || e.role == "protagonist" || in_prose(e).iter().any(|t| mentions(scene, t))
}

/// Timeline events tied to a chapter after this one haven't happened yet.
/// The bible as it stands at `chapter`, and the ids of the chapters after
/// it. An entry's `changes` are things that become true in a chapter (she
/// loses the pen, the bridge falls): only those up to this chapter stay,
/// each with that chapter's title as `since`, and `now` on the ones this
/// chapter makes. Changes tied to a chapter no longer in the outline go.
/// Its `runningSummary` is the story so far up to this chapter, built from
/// the recaps of the chapters before it (see [`crate::writing::memory`]), once the
/// book has any.
pub fn as_of(bible: &Bible, outline: &Outline, chapter: &str) -> (Bible, HashSet<String>) {
    let chapters = &outline.chapters;
    let upto = chapters.iter().position(|c| c.id == chapter).map_or(chapters.len(), |i| i + 1);
    let later = chapters[upto..].iter().map(|c| c.id.clone()).collect();
    let titles: HashMap<String, String> = chapters[..upto].iter().map(|c| (c.id.clone(), c.title.clone())).collect();
    let mut out = bible.clone();
    let recaps = crate::writing::memory::recaps_before(outline, chapter);
    if !recaps.is_empty() || chapters.iter().any(|c| !c.recap.trim().is_empty()) {
        out.running_summary =
            crate::writing::memory::story_so_far(&recaps, &crate::writing::memory::act_recaps(outline), crate::writing::memory::BOOK_WORDS);
    }
    // Who hasn't come in by this chapter. A chapter outside the outline
    // holds nobody back.
    if let Some(here) = chapters.iter().position(|c| c.id == chapter) {
        out.not_yet = bible
            .characters
            .iter()
            .filter_map(|e| {
                let at = entrance(e, outline).filter(|&at| at > here)?;
                let title = chapters[at].title.trim();
                let enters = if title.is_empty() { format!("chapter {}", at + 1) } else { title.to_string() };
                Some(NotYet { name: e.name.clone(), enters, terms: in_prose(e) })
            })
            .collect();
    }
    for e in out.entries_mut() {
        e.changes.retain_mut(|c| {
            let Some(title) = titles.get(&c.chapter) else { return false };
            c.since = title.clone();
            c.now = c.chapter == chapter;
            true
        });
    }
    (out, later)
}

fn not_yet(bible: &Bible, later: &HashSet<String>) -> Vec<TimelineEvent> {
    bible.timeline.iter().filter(|e| !later.contains(&e.chapter)).cloned().collect()
}

/// The bible for one scene. `scene` is the text the model will be shown
/// (plan, nearby prose, the author's direction); `later` the ids of the
/// chapters after this one. With `focus` off, only the timeline is trimmed.
pub fn focus(bible: &Bible, scene: &str, later: &HashSet<String>, focus: bool) -> Focused {
    let total = bible.characters.len() + bible.locations.len();
    select(bible, scene, later, !focus || total <= SMALL)
}

/// Only the entries `text` names (plus the pinned and the protagonists),
/// however small the bible. For checking a chapter, where every entry it
/// doesn't name is a chance for a small model to find a false problem.
pub fn named(bible: &Bible, text: &str, later: &HashSet<String>) -> Bible {
    select(bible, text, later, false).bible
}

/// Lore in the order it's worth its room for a scene: entries the scene
/// names, and pinned ones, first; then rules with no name, which may apply
/// anywhere; then named entries the scene never mentions. In each group,
/// the bible's own order. When a request has to be cut, lore goes from the
/// end (see [`crate::writing::context::fit_write`]).
fn ranked_lore(lore: &[Lore], scene: &str) -> Vec<Lore> {
    let rank = |l: &Lore| match l {
        Lore::Text(_) => 1,
        Lore::Entry(e) if e.name.trim().is_empty() => 1,
        Lore::Entry(e) if e.always || terms(e).iter().any(|t| mentions(scene, t)) => 0,
        Lore::Entry(_) => 2,
    };
    let mut out: Vec<(usize, &Lore)> = lore.iter().map(|e| (rank(e), e)).collect();
    out.sort_by_key(|(r, _)| *r);
    out.into_iter().map(|(_, e)| e.clone()).collect()
}

fn select(bible: &Bible, scene: &str, later: &HashSet<String>, whole: bool) -> Focused {
    let total = bible.characters.len() + bible.locations.len();
    let scene = scene.to_lowercase();
    let pick = |list: &[Entry]| -> Vec<Entry> { list.iter().filter(|e| whole || wanted(e, &scene)).cloned().collect() };
    // Someone not in the story yet stays out, however the rest is chosen,
    // unless the scene brings them in itself.
    let held: Vec<&NotYet> = bible.not_yet.iter().filter(|n| !n.terms.iter().any(|t| mentions(&scene, t))).collect();
    let is_held = |name: &str| {
        let name = name.trim().to_lowercase();
        held.iter().any(|n| n.name.trim().to_lowercase() == name || n.terms.contains(&name))
    };
    let characters = pick(&bible.characters)
        .into_iter()
        .filter(|e| !held.iter().any(|n| n.name == e.name))
        .map(|mut e| {
            // Nor do they come in by way of someone else's relationships.
            e.relationships.retain(|r| !is_held(&r.with));
            e
        })
        .collect();
    let out = Bible {
        characters,
        locations: pick(&bible.locations),
        not_yet: held.into_iter().cloned().collect(),
        timeline: not_yet(bible, later),
        lore: ranked_lore(&bible.lore, &scene),
        ..bible.clone()
    };
    let used = out.characters.iter().chain(&out.locations).map(|e| e.name.clone()).filter(|n| !n.trim().is_empty()).collect();
    Focused { bible: out, used, total }
}

/// For fan fiction: how each entry `text` names differs from canon, as
/// "Name, in this story, unlike canon: …".
pub fn departures(bible: &Bible, text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    bible
        .entries()
        .filter(|e| !e.divergence.trim().is_empty() && in_prose(e).iter().any(|t| mentions(&text, t)))
        .map(|e| format!("{}, in this story, unlike canon: {}", e.name, e.divergence.trim()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{arr_ref, s};
    use serde_json::{Value, json};

    // The tests write bibles as JSON, the way a book's bible.json reads.
    struct Focused {
        bible: Value,
        used: Vec<String>,
        total: usize,
    }

    fn focus(bible: &Value, scene: &str, later: &HashSet<String>, on: bool) -> Focused {
        let f = super::focus(&Bible::read(bible), scene, later, on);
        Focused { bible: f.bible.to_value(), used: f.used, total: f.total }
    }

    fn named(bible: &Value, text: &str, later: &HashSet<String>) -> Value {
        super::named(&Bible::read(bible), text, later).to_value()
    }

    fn as_of(bible: &Value, outline: &Outline, chapter: &str) -> (Value, HashSet<String>) {
        let (b, later) = super::as_of(&Bible::read(bible), outline, chapter);
        (b.to_value(), later)
    }

    fn departures(bible: &Value, text: &str) -> Vec<String> {
        super::departures(&Bible::read(bible), text)
    }

    fn terms(e: &Value) -> Vec<String> {
        super::terms(&Entry::read(e))
    }

    #[test]
    fn lore_the_scene_names_comes_first() {
        let bible = json!({ "characters": [], "locations": [], "lore": [
            { "name": "The Pickwick Club", "description": "Meets in the garret." },
            "Nobody reads Jo's letters.",
            { "name": "Plumfield", "description": "A school, later." },
            { "name": "Pilgrim's Progress", "description": "Their game.", "always": true },
        ] });
        let f = focus(&bible, "jo calls the plumfield meeting to order", &HashSet::new(), true);
        let names: Vec<String> =
            arr_ref(&f.bible, "lore").iter().map(|e| if e.is_string() { s(&json!({ "n": e }), "n") } else { s(e, "name") }).collect();
        assert_eq!(names, ["Plumfield", "Pilgrim's Progress", "Nobody reads Jo's letters.", "The Pickwick Club"]);
    }

    #[test]
    fn the_story_so_far_stops_where_the_chapter_starts() {
        let outline = Outline::read(&json!({ "chapters": [
            { "id": "a", "title": "Playing Pilgrims", "recap": "Jo writes a play." },
            { "id": "b", "title": "A Merry Christmas", "recap": "The girls give away their breakfast." },
            { "id": "c", "title": "The Laurence Boy", "recap": "Jo meets Laurie at the dance." },
        ] }));
        let bible = json!({ "runningSummary": "Everything, Laurie included." });
        let (at_b, _) = as_of(&bible, &outline, "b");
        assert_eq!(at_b["runningSummary"], "Playing Pilgrims: Jo writes a play.");
        let (at_a, _) = as_of(&bible, &outline, "a");
        assert_eq!(at_a["runningSummary"], "", "nothing has happened before the first chapter");
        // A book with no recaps yet keeps the summary it has.
        let plain = Outline::read(&json!({ "chapters": [{ "id": "a" }, { "id": "b" }] }));
        assert_eq!(as_of(&bible, &plain, "b").0["runningSummary"], "Everything, Laurie included.");
    }

    #[test]
    fn the_bible_as_of_a_chapter_holds_only_what_has_happened_by_then() {
        let outline = Outline::read(
            &json!({ "chapters": [{ "id": "a", "title": "Playing Pilgrims" }, { "id": "b", "title": "A Merry Christmas" }, { "id": "c", "title": "The Laurence Boy" }] }),
        );
        let bible = json!({ "characters": [{ "name": "Jo", "changes": [
            { "chapter": "b", "fact": "Jo has lost the pen." },
            { "chapter": "c", "fact": "Jo is in Varrow." },
            { "chapter": "gone", "fact": "A deleted chapter's change." },
        ] }], "lore": ["Tides rule."] });
        let (at, later) = as_of(&bible, &outline, "b");
        let changes = arr_ref(&at["characters"][0], "changes");
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0]["since"], "A Merry Christmas");
        assert_eq!(changes[0]["now"], true, "this chapter makes it");
        assert_eq!(later, HashSet::from(["c".to_string()]));
        let (at, _) = as_of(&bible, &outline, "c");
        assert_eq!(arr_ref(&at["characters"][0], "changes").len(), 2);
        assert!(at["characters"][0]["changes"][0].get("now").is_none());
    }

    /// Little Women, planned: Laurie first comes in at the dance.
    fn march_outline() -> Outline {
        Outline::read(&json!({ "chapters": [
            { "id": "a", "title": "Playing Pilgrims", "summary": "Meg and Beth plan Christmas.", "pov": "Jo March" },
            { "id": "b", "title": "A Merry Christmas", "summary": "The girls give their breakfast to the Hummels.", "beats": ["Hannah keeps the coffee warm"] },
            { "id": "c", "title": "The Laurence Boy", "summary": "At the dance Jo meets Laurie, the boy next door." },
            { "id": "d", "title": "Burdens", "summary": "Laurie lends Jo a book." },
        ] }))
    }

    /// A bible small enough to go whole: Laurie, pinned and a protagonist
    /// besides, would always be sent.
    fn march_bible() -> Bible {
        Bible::read(&json!({ "characters": [
            { "name": "Jo March", "role": "protagonist", "relationships": [{ "with": "Laurie", "is": "best friend" }, { "with": "Beth", "is": "sister" }] },
            { "name": "Beth" },
            { "name": "Theodore Laurence", "aliases": ["Laurie"], "role": "protagonist", "always": true },
        ] }))
    }

    fn cast(b: &Bible) -> Vec<&str> {
        b.characters.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn a_character_enters_where_the_outline_first_names_them_or_where_set() {
        let outline = march_outline();
        let b = march_bible();
        assert_eq!(entrance(&b.characters[0], &outline), Some(0), "the point of view counts");
        assert_eq!(entrance(&b.characters[1], &outline), Some(0));
        let hannah = Entry { name: "Hannah".into(), ..Entry::default() };
        assert_eq!(entrance(&hannah, &outline), Some(1), "so do the beats");
        assert_eq!(entrance(&b.characters[2], &outline), Some(2), "by alias, at the dance");
        let mut laurie = b.characters[2].clone();
        laurie.enters = "b".into();
        assert_eq!(entrance(&laurie, &outline), Some(1), "set by the author");
        laurie.enters = "gone".into();
        assert_eq!(entrance(&laurie, &outline), Some(2), "a deleted chapter falls back to the plan");
        let amy = Entry { name: "Amy".into(), ..Entry::default() };
        assert_eq!(entrance(&amy, &outline), None, "never planned: never held back");
    }

    #[test]
    fn someone_who_comes_in_later_stays_out_of_an_earlier_chapter() {
        let outline = march_outline();
        let bible = march_bible();
        let (at_a, later) = super::as_of(&bible, &outline, "a");
        assert_eq!(
            at_a.not_yet,
            [NotYet { name: "Theodore Laurence".into(), enters: "The Laurence Boy".into(), terms: in_prose(&bible.characters[2]) }]
        );

        // Small bible, protagonist and pinned: still held back.
        let f = super::focus(&at_a, "Meg and Beth plan Christmas.", &later, true);
        assert_eq!(cast(&f.bible), ["Jo March", "Beth"]);
        let jo = &f.bible.characters[0];
        assert_eq!(jo.relationships.iter().map(|r| r.with.as_str()).collect::<Vec<_>>(), ["Beth"], "nor through Jo's friends");
        assert_eq!(f.bible.not_yet.len(), 1, "kept, so the prompt can say why");
        assert!(!f.used.contains(&"Theodore Laurence".to_string()));
        // The checks see the same cast.
        assert_eq!(cast(&super::named(&at_a, "Jo writes.", &later)), ["Jo March"]);

        // From the dance on, he's in.
        let (at_c, later) = super::as_of(&bible, &outline, "c");
        assert!(at_c.not_yet.is_empty());
        assert_eq!(cast(&super::focus(&at_c, "The dance.", &later, true).bible), ["Jo March", "Beth", "Theodore Laurence"]);
    }

    #[test]
    fn the_scene_can_bring_someone_in_early() {
        let outline = march_outline();
        let (at_a, later) = super::as_of(&march_bible(), &outline, "a");
        // The author asks for him, or has already written him in.
        let f = super::focus(&at_a, "Meg and Beth plan Christmas.\nLaurie waves from the window next door.", &later, true);
        assert_eq!(cast(&f.bible), ["Jo March", "Beth", "Theodore Laurence"]);
        assert_eq!(f.bible.characters[0].relationships.len(), 2);
        assert!(f.bible.not_yet.is_empty());
    }

    #[test]
    fn a_chapter_outside_the_outline_holds_nobody_back() {
        let (b, _) = super::as_of(&march_bible(), &march_outline(), "elsewhere");
        assert!(b.not_yet.is_empty());
    }

    fn bible(n: usize) -> Value {
        let mut chars = vec![
            json!({ "name": "Jo March", "role": "protagonist" }),
            json!({ "name": "Beth", "aliases": ["the archivist"] }),
            json!({ "name": "Laurie" }),
            json!({ "name": "The Postmaster" }),
            json!({ "name": "Hannah", "always": true }),
        ];
        for i in chars.len()..n {
            chars.push(json!({ "name": format!("Extra{i}") }));
        }
        json!({ "characters": chars, "locations": [{ "name": "Hillside" }, { "name": "Orchard House" }],
            "timeline": [{ "what": "a" }, { "what": "b", "chapter": "c2" }] })
    }

    fn names(f: &Focused) -> Vec<&str> {
        f.used.iter().map(String::as_str).collect()
    }

    #[test]
    fn a_scene_gets_who_and_where_it_names() {
        let f = focus(&bible(12), "Beth... no, THE ARCHIVIST waited at the orchard house. Laurina laughed.", &HashSet::new(), true);
        assert_eq!(names(&f), ["Jo March", "Beth", "Hannah", "Orchard House"], "protagonist and pinned always; Laurie is not Laurina");
        assert_eq!(f.total, 14);
    }

    #[test]
    fn first_names_count_but_not_titles() {
        assert!(terms(&json!({ "name": "Old Laurence" })).contains(&"laurence".to_string()), "a title is passed over");
        // "The" is not a name, so "the garret" doesn't bring in The Postmaster.
        let f = focus(&bible(12), "jo and the garret", &HashSet::new(), true);
        assert!(!names(&f).contains(&"The Postmaster"));
        let f = focus(&bible(12), "the postmaster's cart", &HashSet::new(), true);
        assert!(names(&f).contains(&"The Postmaster"));
        assert!(mentions("jo's pen", "jo"));
    }

    #[test]
    fn a_check_gets_only_what_it_names_even_from_a_small_bible() {
        let b = named(&bible(5), "Laurie at Hillside", &HashSet::new());
        let names: Vec<String> = arr_ref(&b, "characters").iter().chain(arr_ref(&b, "locations")).map(|e| s(e, "name")).collect();
        assert_eq!(names, ["Jo March", "Laurie", "Hannah", "Hillside"]);
    }

    #[test]
    fn departures_of_who_a_sentence_names() {
        let b = json!({ "characters": [
            { "name": "Severus Snape", "divergence": "Alive." },
            { "name": "Harry Potter", "divergence": "" },
            { "name": "Albus Dumbledore", "divergence": "Retired." },
        ] });
        assert_eq!(departures(&b, "Harry stood at Snape's grave."), ["Severus Snape, in this story, unlike canon: Alive."]);
    }

    #[test]
    fn small_bibles_and_focus_off_go_whole_but_never_spoil() {
        let later = HashSet::from(["c2".to_string()]);
        for f in [focus(&bible(5), "", &later, true), focus(&bible(12), "", &later, false)] {
            assert_eq!(f.used.len(), f.total);
            assert_eq!(f.bible["timeline"], json!([{ "what": "a" }]));
        }
    }
}
