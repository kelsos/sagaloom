//! Checking a chapter: the first reader, voice, arcs, continuity, point of view and dialogue.

use super::*;

/// A first reader's response to one chapter: where a reader is pulled in,
/// slowed down, lost or bored, each tied to a numbered sentence so it can
/// be shown in the text. Not an edit: no rewrites, no grammar.
pub fn critique_messages(meta: &Meta, ch: &Chapter, sentences: &[&str], before: &str, frame: &str) -> Messages {
    let numbered: Vec<String> = sentences.iter().take(600).enumerate().map(|(i, s)| format!("[{}] {s}", i + 1)).collect();
    let before = if before.trim().is_empty() { String::new() } else { format!("\nTHE STORY SO FAR: {}\n", before.trim()) };
    let frame = if frame.trim().is_empty() { String::new() } else { format!("\n{}\n", frame.trim()) };
    let user = tpl(
        r#"BOOK: ${title}. Genre: ${genre}. POV: ${pov}. Tense: ${tense}.
${before}${frame}
CHAPTER: ${chapter}, sentence by sentence:
${text}

Read this chapter as a keen reader of ${genre} would, and say honestly how it reads. Note up to eight moments:
- "works": a moment that grips, moves or delights you. Always find at least one.
- "pacing": where it drags (too much of the same, a scene that has done its job) or rushes past something that needed room.
- "clarity": where you lose track of who is speaking, where people are, or what just happened.
- "interest": where your attention drifts, or you stop caring what happens next.
- "dialogue": a line no one would say, or talk that only delivers information.
- "character": someone acting out of character, or a reaction that is missing.
For each: the sentence's number and one or two plain sentences on how it reads to you and why. Don't rewrite it, and don't comment on grammar or spelling.
Then the ending: does it make you want to read on? "pull" is strong, some or weak, and "why" says why in one sentence.

Return JSON: {"notes":[{"kind":"pacing","sentence":12,"note":"..."}],"ending":{"pull":"some","why":"..."}}"#,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("genre", or(&meta.genre, "fiction")),
            ("pov", or(&meta.pov, "not set")),
            ("tense", or(&meta.tense, "not set")),
            ("before", &before),
            ("frame", &frame),
            ("chapter", or(&ch.title, "Untitled")),
            ("text", &numbered.join("\n")),
        ],
    );
    vec![
        Message::system(
            "You are a thoughtful first reader giving an author honest, specific feedback on a chapter. Be kind but candid. Respond with JSON only.",
        ),
        Message::user(user),
    ]
}

/// The author's voice as a style guide: concrete rules, each shown by an
/// example from their own text, grounded in measured numbers.
pub fn voice_messages(meta: &Meta, measures: &[String], excerpts: &[String]) -> Messages {
    let shown: Vec<String> = excerpts.iter().enumerate().map(|(i, e)| format!("PASSAGE {}:\n{e}", i + 1)).collect();
    let user = tpl(
        r#"BOOK: ${title}. Genre: ${genre}. POV: ${pov}. Tense: ${tense}.

MEASURED ACROSS THE AUTHOR'S CHAPTERS:
${measures}

PASSAGES IN THE AUTHOR'S OWN VOICE:
${passages}

Describe this author's voice as a style guide another writer could follow to sound like them. Give five to eight rules, each specific to THIS voice (not general writing advice): sentence rhythm, how dialogue is handled, how description works, word choice, what the prose avoids. Use the measurements: say "short sentences, often under six words" rather than "varied sentences".
For each rule, an example: a short phrase or sentence copied exactly from the passages that shows it.

Return JSON: {"rules":[{"rule":"...","example":"..."}]}"#,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("genre", or(&meta.genre, "fiction")),
            ("pov", or(&meta.pov, "not set")),
            ("tense", or(&meta.tense, "not set")),
            ("measures", &measures.join("\n")),
            ("passages", &shown.join("\n\n")),
        ],
    );
    vec![
        Message::system("You are a perceptive editor who can describe any author's voice precisely. Respond with JSON only."),
        Message::user(user),
    ]
}

/// Where each character the chapter shows stands by its end: what they
/// want, have learned or lost, how they feel toward the people around them.
/// `cast` gives each name with their overall arc and where they stood
/// before this chapter.
pub fn arcs_messages(meta: &Meta, ch: &Chapter, sentences: &[&str], cast: &[(String, String, String)]) -> Messages {
    let numbered: Vec<String> = sentences.iter().take(600).enumerate().map(|(i, s)| format!("[{}] {s}", i + 1)).collect();
    let people: Vec<String> = cast
        .iter()
        .map(|(name, arc, before)| {
            let mut line = format!("- {name}");
            if !arc.trim().is_empty() {
                line.push_str(&format!(". Their arc: {}", arc.trim().trim_end_matches('.')));
            }
            if !before.trim().is_empty() {
                line.push_str(&format!(". Before this chapter: {}", before.trim().trim_end_matches('.')));
            }
            line.push('.');
            line
        })
        .collect();
    let user = tpl(
        r#"BOOK: ${title}.

CHARACTERS:
${people}

CHAPTER: ${chapter}, sentence by sentence:
${text}

For each of these characters who appears in this chapter, say in one sentence where they stand by its end: what they want now, what they have learned, gained or lost, and how they feel toward the people around them. Say only what the chapter shows. Leave out characters it doesn't show.
- sentence: the number of the sentence that shows it best.

Return JSON: {"characters":[{"name":"...","stands":"...","sentence":4}]}"#,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("people", &people.join("\n")),
            ("chapter", or(&ch.title, "Untitled")),
            ("text", &numbered.join("\n")),
        ],
    );
    vec![
        Message::system("You are a story editor tracking how a novel's characters change. Be precise and factual. Respond with JSON only."),
        Message::user(user),
    ]
}

/// Find where a chapter contradicts the bible or the story so far. Two
/// steps, because small models find far more when they first write down the
/// facts that apply: the facts about who and what the chapter names, then
/// each sentence that breaks one, quoting both sides. `bible` should hold
/// only what the chapter names (see [`crate::writing::relevance::named`]).
pub fn continuity_messages(meta: &Meta, bible: &Bible, ch: &Chapter, frame: &str) -> Messages {
    let summary = &bible.running_summary;
    let user = tpl(
        r#"BOOK: ${title}. Genre: ${genre}. POV: ${pov}. Tense: ${tense}.

THE STORY BIBLE:
${bible}
${canon}
THE STORY SO FAR:
${summary}

CHAPTER: ${chapter}
${frame}"""${text}"""

CHECK THIS CHAPTER AGAINST THE BIBLE and the story so far, in two steps.

Step 1, facts: for each character, place or rule that appears in the chapter, copy every fact from the bible or the story so far that the chapter's text could break: what they can and cannot do, how they look, their age and kin, what they know, where they are, whether they are alive. One short line each, naming who or what it is about.

Step 2, issues: read the chapter one sentence at a time against those facts. List each sentence that breaks one.
- quote: the exact words from the chapter, copied character for character, a phrase or one sentence long.
- contradicts: the exact words from the bible or the story so far that the quote cannot be true alongside, copied character for character.
- problem: one sentence saying what is wrong.
- Something the bible and the story so far don't mention is never an issue: new events, places, objects and details are how a story moves on. If nothing breaks a fact, return an empty list. At most eight.${canonRule}${frameRule}

Return JSON: {"facts":["..."],"issues":[{"quote":"...","contradicts":"...","problem":"..."}]}"#,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("genre", or(&meta.genre, "unspecified")),
            ("pov", &meta.pov),
            ("tense", &meta.tense),
            ("bible", or(&context::bible_block(bible), "(empty)")),
            ("summary", or(summary, "(nothing yet)")),
            ("canon", &context::canon_block(bible).map(|c| format!("\nFAN FICTION: {c}\n")).unwrap_or_default()),
            ("frame", &if frame.is_empty() { String::new() } else { format!("{frame}\n") }),
            (
                "frameRule",
                if frame.is_empty() {
                    ""
                } else {
                    "\n- The lines above the chapter are facts too: a sentence telling what someone other than the point-of-view character thinks or feels from inside breaks the point of view, and a time that doesn't fit the chapters around it breaks the order. Quote the line it breaks as \"contradicts\"."
                },
            ),
            (
                "canonRule",
                if context::canon_block(bible).is_some() {
                    "\n- This is fan fiction: a sentence that goes back to canon where this story departs from it (the departures above, and each \"unlike canon\" in the bible) is an issue; quote the departure it breaks as \"contradicts\"."
                } else {
                    ""
                },
            ),
            ("chapter", or(&ch.title, "Untitled")),
            ("text", &clip(&ch.content, 24000)),
        ],
    );
    vec![
        Message::system(
            "You are a continuity editor for a novel. You flag contradictions, never matters of taste. Respond with JSON only.",
        ),
        Message::user(user),
    ]
}

/// Whether one sentence tells what someone other than `pov` thinks or
/// feels from inside: a slip in a chapter told from inside `pov` alone. The
/// model names the inner words and whose they are, which the server checks.
pub fn pov_messages(pov: &str, sentence: &str) -> Messages {
    let user = format!(
        r#"This chapter is told from inside {pov} alone. It may tell {pov}'s own thoughts and feelings. For anyone else it may only show what {pov} could see or hear.

Inner (only the person themself knows): felt, thought, wished, knew, feared, hoped, wanted, remembered, was ashamed, was sure.
Seen from outside (anyone could see it): looked, said, frowned, blushed, shrugged, a red face, a silence, tears.

SENTENCE: "{sentence}"

innerWords: the exact words of the sentence that tell someone's inner thoughts or feelings, or empty if there are none.
whose: whose inner thoughts or feelings those are, or empty.

Return JSON: {{"innerWords":"<words from the sentence, or empty>","whose":"<a name, or empty>"}}"#
    );
    vec![Message::system("You are a careful editor of point of view in fiction. Respond with JSON only."), Message::user(&user)]
}

/// One sentence against one fact: is it really a contradiction? Asked of
/// each issue the check finds; saying what each side says before deciding
/// is what lets a small model tell "reads aloud" from "holds it up".
pub fn contradiction_messages(fact: &str, sentence: &str) -> Messages {
    let user = format!(
        r#"FACT from the story bible: "{fact}"
SENTENCE from the novel: "{sentence}"

First say in a few words what the sentence says happens, then what the fact says is true. Then decide: if the fact is true, could the sentence still happen exactly as written, with nobody pretending or mistaken? If it could not, it is a contradiction.
It is NOT a contradiction if the sentence adds something new the fact doesn't speak to.

Return JSON: {{"sentenceSays":"...","factSays":"...","contradiction":true|false}}"#
    );
    vec![Message::system("You are a careful continuity editor. Respond with JSON only."), Message::user(&user)]
}

/// The same question turned around, so that yes is the harmless answer.
/// Small models lean one way or the other on each wording (one flags
/// anything near the fact, another clears what it should flag), so a
/// finding stands only when both wordings call it a contradiction.
pub fn compatible_messages(fact: &str, sentence: &str) -> Messages {
    let user = format!(
        r#"FACT from the story bible: "{fact}"
SENTENCE from the novel: "{sentence}"

First say in a few words what the sentence says happens, then what the fact says is true. Then answer: if the fact is true, could the sentence still happen exactly as written? Adding something new, or mentioning the same person, place or thing, is fine: answer true. Answer false only when the sentence shows something the fact says cannot be.

Return JSON: {{"sentenceSays":"...","factSays":"...","canBothBeTrue":true|false}}"#
    );
    vec![Message::system("You are a careful continuity editor. Respond with JSON only."), Message::user(&user)]
}

/// Who says each numbered paragraph of dialogue. `cast` is each character
/// with how they talk; `lines` are the chapter's paragraphs with speech in
/// them, in order, so the model can follow who answers whom.
pub fn speakers_messages(meta: &Meta, cast: &[(String, String)], lines: &[String]) -> Messages {
    let cast: Vec<String> = cast.iter().map(|(name, voice)| format!("- {name}: {voice}")).collect();
    let numbered: Vec<String> = lines.iter().enumerate().map(|(i, l)| format!("[{}] {l}", i + 1)).collect();
    let user = tpl(
        r#"BOOK: ${title}. Genre: ${genre}.

THE CHARACTERS, and how each talks:
${cast}

THE CHAPTER'S DIALOGUE, paragraph by paragraph:
${lines}

For each numbered paragraph, say who speaks in it: one of the characters above, or "other" for anyone else. Go by the speech tags, and where there are none, by who answers whom.

Return JSON: {"lines":[{"line":1,"speaker":"..."}]}"#,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("genre", or(&meta.genre, "fiction")),
            ("cast", &cast.join("\n")),
            ("lines", &numbered.join("\n")),
        ],
    );
    vec![Message::system("You are a careful dialogue editor. Respond with JSON only."), Message::user(user)]
}

/// Whether `name` would say `speech`, going by how they talk: one short
/// question, cheap enough to ask three times.
pub fn voice_fit_messages(name: &str, voice: &str, speech: &str) -> Messages {
    let user = format!(
        r#"HOW {name} TALKS: {voice}
A LINE {name} SAYS IN THE STORY: "{speech}"

First say in a few words how the line sounds: its words, its rhythm, its manner. Then decide: does it sound like {name}, going by how they talk? Answer false only if it clearly doesn't: an ordinary line fits anyone.

Return JSON: {{"heard":"...","soundsLikeThem":true|false}}"#
    );
    vec![Message::system("You are a careful dialogue editor. Respond with JSON only."), Message::user(&user)]
}
