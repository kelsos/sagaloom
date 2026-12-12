//! Recaps for the story so far: a chapter a stretch at a time, and a finished act.

use super::*;

/// A recap of one stretch of a chapter (see [`crate::writing::memory`]): what
/// happens in it, for the story so far of the chapters after it. `part` and
/// `of` count the stretches; `earlier` is the recap of the stretches before
/// this one, so the model carries on from it rather than repeating it.
pub fn recap_messages(title: &str, text: &str, earlier: &str, part: usize, of: usize) -> Messages {
    let (what, length) = if of == 1 {
        (format!("the chapter \"{title}\""), "80 to 150 words")
    } else {
        (format!("part {part} of {of} of the chapter \"{title}\""), "50 to 100 words")
    };
    let earlier = if earlier.trim().is_empty() { String::new() } else { format!("# EARLIER IN THIS CHAPTER\n{}\n\n", earlier.trim()) };
    let user = format!(
        r#"{earlier}# THE TEXT: {what}
{text}

# TASK
Recap this text in {length}, for a writer who will carry the story on. Tell what happens, as events: each sentence says who did what.
- What happens once matters most: something hidden, found, lost, given, sold, promised, learned or decided. Put in every one, with its specifics: what, by whom, and where, as exactly as the text says it: the very spot, not just the room. Start with the one that changes the story most.
- What happens every day, or over and over, gets one short sentence at most.
- Say who did each thing as the text says it: whose letter, who sold what. His, her and their belong to the person the sentence is about, not to whoever the chapter follows. Never move an action to someone else, and never give anyone a relation (grandfather, mother, owner) the text doesn't give them.
- Start with an event, not with the chapter: no "The chapter focuses on". Don't comment on the text, its style or what it leaves out.
Use names, not pronouns, and plain past tense. Only what is in this text: nothing from before it or guessed about what comes next.

Return JSON: {{"summary":"..."}}"#,
        text = text.trim()
    );
    vec![
        Message::system(
            "You keep the notes a novelist relies on to remember what has happened in their book. Plain and factual, no judgement of the writing. Respond with JSON only.",
        ),
        Message::user(user),
    ]
}

/// Recap an act from its chapters' recaps, shorter than they are together:
/// it stands in for them when the story so far runs long.
pub fn act_recap_messages(act: &str, chapters: &[(&str, &str)]) -> Messages {
    let listed: Vec<String> =
        chapters.iter().map(|(title, recap)| format!("{}: {}", if title.is_empty() { "Untitled" } else { title }, recap)).collect();
    let total: usize = chapters.iter().map(|(_, r)| r.split_whitespace().count()).sum();
    // Small models copy the recaps out again unless held to well under their length.
    let user = format!(
        r#"# THE CHAPTERS OF {act}, each by its recap, in order
{chapters}

# TASK
Sum up this act in at most {limit} words, for a writer who will carry the story on. The recaps above are {total} words; yours stands in for all of them, so choose. Keep only what later chapters must remember: what is hidden, found, lost, given, sold, promised, learned or decided, and who did it. Leave out scenery, meals, games and what only fills a chapter.
- Write your own sentences; don't copy the recaps' sentences one after another.
- Say who did each thing as the recaps say it. Never move an action to someone else, and never add a person, a relation or a detail the recaps don't give.
- Start with an event, not with the act or its name. Don't comment on the story.
Use names, not pronouns, and plain past tense.

Return JSON: {{"summary":"..."}}"#,
        act = act.to_uppercase(),
        chapters = listed.join("\n"),
        limit = crate::writing::memory::act_words(total),
    );
    vec![
        Message::system(
            "You keep the notes a novelist relies on to remember what has happened in their book. Plain and factual, no judgement of the writing. Respond with JSON only.",
        ),
        Message::user(user),
    ]
}
