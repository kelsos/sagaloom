//! Reading a chapter back: the parts of the checks that need no model.
//! What a continuity check is told about the chapter's place in the book,
//! the facts an issue is put against, and the lines a voice check reads.
//! The model calls that use them run in `api::checks`.

use crate::domain::{Bible, Chapter, Entry, Outline};
use crate::writing::{memory, relevance};

/// The story so far as it stands at the start of `chapter`: the recaps of
/// the chapters before it, or for a book without recaps yet, the summary
/// kept in the bible.
pub fn story_before(bible: &Bible, outline: &Outline, chapter: &str) -> String {
    let recaps = memory::recaps_before(outline, chapter);
    if recaps.is_empty() {
        bible.running_summary.clone()
    } else {
        memory::story_so_far(&recaps, &memory::act_recaps(outline), memory::BOOK_WORDS)
    }
}

/// A chapter's point of view and time, and the times of the chapters
/// either side, as lines for a continuity check ("This chapter is told from
/// Beth's point of view."). Empty if none are set.
pub fn chapter_frame(outline: &Outline, chapter_id: &str) -> String {
    let chapters = &outline.chapters;
    let Some(at) = chapters.iter().position(|c| c.id == chapter_id) else { return String::new() };
    let ch = &chapters[at];
    let mut lines = Vec::new();
    let pov = &ch.pov;
    if !pov.trim().is_empty() {
        lines.push(format!("This chapter is told from {}'s point of view.", pov.trim()));
    }
    let when = |c: &Chapter| c.when.trim().trim_end_matches('.').to_string();
    if !when(ch).is_empty() {
        lines.push(format!("This chapter takes place {}.", when(ch)));
        if let Some(before) = at.checked_sub(1).map(|i| &chapters[i]).filter(|c| !when(c).is_empty()) {
            lines.push(format!("The chapter before it, “{}”, takes place {}.", before.title, when(before)));
        }
        if let Some(after) = chapters.get(at + 1).filter(|c| !when(c).is_empty()) {
            lines.push(format!("The chapter after it, “{}”, takes place {}.", after.title, when(after)));
        }
    }
    lines.join("\n")
}

/// The facts an issue's sentences are put against, one at a time, shortest
/// and most telling first. In fan fiction that's what this story changes:
/// the book's own divergence and how the people and places the quote names
/// differ from canon. Then the fact the check cited, without those repeated.
/// One long fact with the difference buried in it is what a small model
/// answers wrongly ("Potions master, sharp and private. In this story…
/// Alive" doesn't contradict a grave; "Snape is alive" does).
pub fn facts_to_confirm(bible: &Bible, quote: &str, cited: &str) -> Vec<String> {
    let departures = relevance::departures(bible, quote);
    let mut facts: Vec<String> = Vec::new();
    let book = bible.divergence.clone();
    if !departures.is_empty() && !book.trim().is_empty() {
        facts.push(format!("In this story: {}", book.trim()));
    }
    facts.extend(departures);
    let mut cited = cited.trim().to_string();
    // The entry as the check quoted it repeats its divergence: keep what it adds.
    if let Some(at) = cited.find("In this story, unlike canon:") {
        cited.truncate(at);
    }
    let cited = cited.trim().trim_end_matches(':').trim();
    if !cited.is_empty() && !facts.iter().any(|f| f.contains(cited)) {
        facts.push(cited.to_string());
    }
    facts
}

/// Word starts that tell an inner state: what only the person themself knows.
pub const INNER: &[&str] = &[
    "felt", "feel", "thought", "think", "wish", "knew", "know", "fear", "hope", "want", "remember", "ashamed", "shame", "sure", "wonder",
    "believ", "realis", "realiz", "hate", "hated", "love", "worr", "regret", "dread", "long", "guilt", "suspect", "decid", "doubt",
];

/// The words spoken in a paragraph: what is between its quote marks, curly
/// or straight. Single quotes are left alone: they are apostrophes too.
pub fn speech(paragraph: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = paragraph;
    while let Some(i) = rest.find(['“', '"']) {
        let open = if rest[i..].starts_with('“') { '“' } else { '"' };
        let after = &rest[i + open.len_utf8()..];
        let Some(j) = after.find(if open == '“' { ['”', '“'] } else { ['"', '"'] }) else { break };
        let said = after[..j].trim();
        if !said.is_empty() {
            out.push(said);
        }
        let close = after[j..].chars().next().map_or(1, char::len_utf8);
        rest = &after[j + close..];
    }
    out
}

/// How a character talks, for the voice check: their voice notes and a few
/// of the lines the bible gives them. Empty if it has neither.
pub fn voice_of(entry: &Entry) -> String {
    let lines: Vec<String> = entry.lines.iter().filter(|l| !l.trim().is_empty()).take(4).map(|l| format!("“{}”", l.trim())).collect();
    let mut parts = vec![entry.voice.trim().to_string()];
    if !lines.is_empty() {
        parts.push(format!("Says things like {}", lines.join(" ")));
    }
    parts.retain(|p| !p.is_empty());
    parts.join(" ")
}

/// Most lines of dialogue a voice check reads, and most it asks about.
pub const VOICE_LINES: usize = 120;

pub const VOICE_ASKED: usize = 30;

/// Lines shorter than this fit anyone ("Sit." "Where?").
pub const VOICE_MIN_WORDS: usize = 6;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Entry;
    use serde_json::json;

    #[test]
    fn fan_fiction_is_confirmed_against_what_the_story_changes_first() {
        let bible = json!({
            "fandom": "Harry Potter",
            "divergence": "Snape is alive and teaches at Hogwarts.",
            "characters": [{ "name": "Severus Snape", "divergence": "Alive; teaches Defence Against the Dark Arts." }],
        });
        let quote = "He stood at Snape’s grave.";
        let cited =
            "Severus Snape: Potions master, sharp and private. In this story, unlike canon: Alive; teaches Defence Against the Dark Arts.";
        assert_eq!(
            facts_to_confirm(&Bible::read(&bible), quote, cited),
            [
                "In this story: Snape is alive and teaches at Hogwarts.",
                "Severus Snape, in this story, unlike canon: Alive; teaches Defence Against the Dark Arts.",
                "Severus Snape: Potions master, sharp and private.",
            ]
        );
        // Not fan fiction, or a quote naming no one who differs: the cited fact alone.
        assert_eq!(facts_to_confirm(&Bible::default(), "She read aloud.", "Jo cannot read."), ["Jo cannot read."]);
        assert_eq!(facts_to_confirm(&Bible::read(&bible), "Harry came back.", "Hogwarts is in Scotland."), ["Hogwarts is in Scotland."]);
    }

    #[test]
    fn speech_is_what_is_between_the_quote_marks() {
        assert_eq!(
            speech("“Christmas won’t be Christmas,” Jo said. “Not without presents.”"),
            ["Christmas won’t be Christmas,", "Not without presents."]
        );
        assert_eq!(speech(r#"Meg sighed. "It's so dreadful to be poor!""#), ["It's so dreadful to be poor!"]);
        assert!(speech("Jo's garret was cold.").is_empty(), "an apostrophe isn't a quote");
    }

    #[test]
    fn a_voice_is_its_notes_and_a_few_lines() {
        let jo = Entry::read(
            &json!({ "name": "Jo", "voice": "Blunt, slangy.", "lines": ["Christopher Columbus!", " ", "I hate affected, niminy-piminy chits!"] }),
        );
        assert_eq!(voice_of(&jo), "Blunt, slangy. Says things like “Christopher Columbus!” “I hate affected, niminy-piminy chits!”");
        assert_eq!(voice_of(&Entry::read(&json!({ "name": "Beth" }))), "");
    }

    #[test]
    fn a_chapter_frame_names_its_point_of_view_and_its_neighbours_times() {
        let outline = Outline::read(&json!({ "chapters": [
            { "id": "a", "title": "Playing Pilgrims", "when": "Christmas Eve." },
            { "id": "b", "title": "A Merry Christmas", "pov": "Jo", "when": "Christmas morning" },
            { "id": "c", "title": "The Laurence Boy" },
        ] }));
        assert_eq!(
            chapter_frame(&outline, "b"),
            "This chapter is told from Jo's point of view.\nThis chapter takes place Christmas morning.\nThe chapter before it, “Playing Pilgrims”, takes place Christmas Eve."
        );
        assert_eq!(chapter_frame(&outline, "c"), "");
        assert_eq!(chapter_frame(&outline, "missing"), "");
    }
}
