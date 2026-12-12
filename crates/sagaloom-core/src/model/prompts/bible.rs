//! Reading a chapter for the bible: what it changes, the threads it touches, its plan, and wiki pages and tidies.

use super::*;

/// Re-read a written chapter and say what it now does, in the outline's
/// terms: a short summary and its beats in order. The old plan is shown for
/// its style and length, not as something to keep.
/// Which of a book's plot threads a chapter's text touches, each with the
/// sentence that does it (by number) and what it does there.
pub fn thread_touches_messages(meta: &Meta, threads: &[Thread], ch: &Chapter, sentences: &[&str]) -> Messages {
    let listed: Vec<String> = threads
        .iter()
        .enumerate()
        .map(|(i, t)| {
            if t.note.trim().is_empty() { format!("[{}] {}", i + 1, t.name) } else { format!("[{}] {}: {}", i + 1, t.name, t.note.trim()) }
        })
        .collect();
    let numbered: Vec<String> = sentences.iter().take(400).enumerate().map(|(i, s)| format!("[{}] {s}", i + 1)).collect();
    let user = tpl(
        r#"BOOK: ${title}.

THE PLOT THREADS:
${threads}

CHAPTER: ${chapter}, sentence by sentence:
${text}

Which of these threads does this chapter really touch? For each, give the sentence that touches it most clearly and what the chapter does with it: "setup" if it first plants the thread, "advance" if it moves it on, "payoff" if it resolves it. Leave out threads the chapter doesn't touch; most chapters touch only one or two.
- thread: the thread's number.
- sentence: the sentence's number.

Return JSON: {"touches":[{"thread":1,"role":"advance","sentence":3}]}"#,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("threads", &listed.join("\n")),
            ("chapter", or(&ch.title, "Untitled")),
            ("text", &numbered.join("\n")),
        ],
    );
    vec![
        Message::system("You are a story editor tracking a novel's plot threads. Be strict and factual. Respond with JSON only."),
        Message::user(user),
    ]
}

/// Find the plot threads running through an outline: each with the chapters
/// that set it up, move it on and pay it off, by their numbers.
pub fn threads_messages(meta: &Meta, outline: &Outline, bible: &Bible) -> Messages {
    let chapters: Vec<String> = outline
        .chapters
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let beats = if c.beats.is_empty() { String::new() } else { format!(" Beats: {}", c.beats.join("; ")) };
            format!("[{}] {}: {}{beats}", i + 1, or(&c.title, "Untitled"), c.summary)
        })
        .collect();
    let known: Vec<String> = bible.threads.iter().map(|t| t.name.clone()).filter(|n| !n.trim().is_empty()).collect();
    let user = tpl(
        r#"BOOK: ${title}. Genre: ${genre}.
Premise: ${premise}

THE OUTLINE, chapter by chapter:
${chapters}

THREADS ALREADY TRACKED (don't list these again): ${known}

List the plot threads that run through this outline: a mystery, a promise, an object that matters, a relationship that changes, a danger that grows. Only threads the outline itself shows, each touching at least two chapters.
- name: a short name, three to six words ("the stolen ledger", "Jo and Beth").
- note: one plain sentence on what the question or tension is.
- chapters: the chapters that touch it, by number, each with its role: "setup" where it is first planted, "advance" where it moves on, "payoff" where it is resolved. A thread the outline never resolves has no payoff.

Return JSON: {"threads":[{"name":"...","note":"...","chapters":[{"n":1,"role":"setup"}]}]}"#,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("genre", or(&meta.genre, "unspecified")),
            ("premise", or(&meta.premise, "(none)")),
            ("chapters", &chapters.join("\n")),
            ("known", or(&known.join(", "), "(none)")),
        ],
    );
    vec![
        Message::system("You are a story editor tracking a novel's plot threads. Be concise. Respond with JSON only."),
        Message::user(user),
    ]
}

pub fn chapter_plan_messages(meta: &Meta, ch: &Chapter) -> Messages {
    let beats = ch.beats.iter().map(|b| format!("- {b}")).collect::<Vec<_>>().join("\n");
    let user = tpl(
        r#"BOOK: ${title}. Genre: ${genre}. POV: ${pov}. Tense: ${tense}.

CHAPTER: ${chapter}

THE PLAN WRITTEN BEFORE THIS CHAPTER WAS DRAFTED (match its style and length; its content may be out of date):
Summary: ${summary}
Beats:
${beats}

THE CHAPTER AS IT IS NOW WRITTEN:
"""${text}"""

Rewrite the summary and beats so they describe what this text actually does.
- summary: one to three sentences, present tense, about what happens and what changes for the characters.
- beats: three to six short lines, in the order they happen in the text.
- Describe only what is on the page. Don't carry over planned events the text doesn't contain, and don't invent any.

Return JSON: {"summary":"...","beats":["..."]}"#,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("genre", or(&meta.genre, "unspecified")),
            ("pov", &meta.pov),
            ("tense", &meta.tense),
            ("chapter", or(&ch.title, "Untitled")),
            ("summary", or(&ch.summary, "(none)")),
            ("beats", or(&beats, "(none)")),
            ("text", &clip(&ch.content, 24000)),
        ],
    );
    vec![
        Message::system("You keep a novel's outline true to its manuscript. Be concise and factual. Respond with JSON only."),
        Message::user(user),
    ]
}

/// Read a written chapter for what it adds to the bible, sentence by
/// sentence: lasting facts about people, places and rules the bible doesn't
/// have, then the events to remember. Numbering the sentences makes a small
/// model go through all of them instead of skimming, and ties each fact to
/// the sentence it came from. The server groups the facts into entries
/// (see [`crate::plan::bible::proposals`]); asked to rewrite an entry's
/// description instead, small models mostly copy it back.
pub fn bible_update_messages(meta: &Meta, bible: &Bible, ch: &Chapter, sentences: &[&str]) -> Messages {
    // As many sentences as fit the usual budget for a chapter's text.
    let mut budget = 24000usize;
    let listed: Vec<String> = sentences
        .iter()
        .take_while(|s| {
            let fits = s.len() <= budget;
            budget = budget.saturating_sub(s.len());
            fits
        })
        .enumerate()
        .map(|(i, s)| format!("[{}] {s}", i + 1))
        .collect();
    let user = tpl(
        r#"BOOK: ${title}. Genre: ${genre}.

THE STORY BIBLE AS IT STANDS:
${bible}

CHAPTER: ${chapter}, sentence by sentence:
${text}

WHAT THIS CHAPTER ADDS TO THE BIBLE. Go through the sentences in order, every one of them. For each, list what it tells us that stays true beyond this scene and that the bible above doesn't already say: about a person (who they are, their past, their family, their body, what they can or cannot do, their work, what they know or want, what they are to someone), a place, or a rule of the world. What someone merely does in this scene is not one. Most sentences add nothing; give those an empty list.
- n: the sentence's number.
- about: the name of the person, place or rule, as the bible names it if it's there, or as the text names it if it's new. When the sentence says he, she, his or her, work out from the sentences before it who that is, and use their name.
- kind: character, location or rule.
- fact: one short plain sentence, saying only what that sentence says, with names in place of he and she.
- change: true when this chapter is where it becomes true, so it wasn't before (someone loses or gains something, is hurt, learns a secret, moves, changes sides, dies, a place is destroyed); false when it was already so and the chapter just tells us.

Then events: what happens in this chapter that later chapters must remember, in order, at most six, said plainly as the text says it. "when" is a time in the story if the text gives one, else empty.

Return JSON: {"sentences":[{"n":1,"facts":[{"about":"...","kind":"...","fact":"...","change":false}]}],"events":[{"when":"...","what":"..."}]}"#,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("genre", or(&meta.genre, "unspecified")),
            ("bible", or(&context::bible_block(bible), "(empty)")),
            ("chapter", or(&ch.title, "Untitled")),
            ("text", &listed.join("\n")),
        ],
    );
    vec![
        Message::system("You keep a novel's story bible true to its manuscript. Be concise and factual. Respond with JSON only."),
        Message::user(user),
    ]
}

/// Read a wiki page's prose, sentence by sentence, for lasting facts about
/// the one character or place it's about (its infobox is taken as it
/// stands). Plot history and other people are left out: the bible keeps
/// what someone is, not everything that happened to them.
pub fn wiki_facts_messages(name: &str, kind: &str, fandom: &str, sentences: &[&str], first: usize) -> Messages {
    let listed: Vec<String> = sentences.iter().enumerate().map(|(i, s)| format!("[{}] {s}", i + first)).collect();
    let what = match kind {
        "location" => "where it is, what it looks like, what is there, who runs or lives in it, what it is known for",
        "lore" => "how it works, what it can and cannot do, what it costs, who uses it",
        _ => "who they are, their past, their family, how they look, what they can do, what they are like, what they are to others",
    };
    let canon = if fandom.trim().is_empty() { String::new() } else { format!(" in {}", fandom.trim()) };
    let user = format!(
        r#"From the wiki page about {name}, a {kind}{canon}, sentence by sentence:
{text}

Go through the sentences in order, every one of them. For each, list what it tells us about {name} that stays true: {what}. Leave out plot (what happened in one story, in order) and facts about anyone or anything else. Most sentences add nothing; give those an empty list.
- n: the sentence's number.
- facts: each a short, complete sentence that starts with "{name}" (or "He" / "She"), saying only what that sentence says.

Then voice: {voice}

Return JSON: {{"sentences":[{{"n":1,"facts":["<a complete sentence about {name}>"]}}],"voice":"<how {name} speaks, or empty>"}}"#,
        text = listed.join("\n"),
        voice = if kind == "character" {
            format!(
                "how {name} speaks, if the sentences say (their manner, habits of speech, the kind of words they use), in one sentence; else empty."
            )
        } else {
            "leave it empty.".to_string()
        }
    );
    vec![
        Message::system("You build a story bible from reference pages. Be concise and factual. Respond with JSON only."),
        Message::user(&user),
    ]
}

/// What each person in a wiki page's Relationships section is to `name`,
/// in a few words, from the opening of what the page says about them.
pub fn wiki_relations_messages(name: &str, relations: &[(String, String)]) -> Messages {
    let listed: Vec<String> = relations.iter().enumerate().map(|(i, (who, text))| format!("[{}] {who}: {text}", i + 1)).collect();
    let user = format!(
        r#"From the wiki page about {name}, what it says about the people in their life:
{text}

For each, say what that person is to {name}: specific to the two of them, 3 to 8 words, using the text's own words where you can ("childhood best friend, the love of his life", "loathed him, yet protected him"). Not a bare label like "friend" or "enemy". Only what the text says.
- n: the number.
- is: those words.

Return JSON: {{"relationships":[{{"n":1,"is":"<what they are to {name}>"}}]}}"#,
        text = listed.join("\n")
    );
    vec![
        Message::system("You build a story bible from reference pages. Be concise and factual. Respond with JSON only."),
        Message::user(&user),
    ]
}

/// Rewrite one entry's description compactly: the same facts, fewer words.
/// Imports and chapter updates append facts one by one; this folds them back
/// into something a model (and the author) can take in at a glance.
pub fn tidy_messages(name: &str, kind: &str, description: &str) -> Messages {
    let user = format!(
        r#"A story-bible entry for {name}, a {kind}, built up fact by fact:
"""{description}"""

Rewrite it as one compact description of {name}.
- Keep every fact: names, dates, places, numbers, relationships, abilities, looks.
- Merge facts that say the same thing, and drop filler and repetition.
- Short plain sentences. Group small facts ("Hair and eyes: black").
- Add nothing that isn't there.

Return JSON: {{"description":"<the compact description>"}}"#
    );
    vec![Message::system("You edit a novel's story bible. Be concise and exact. Respond with JSON only."), Message::user(&user)]
}

/// The second turn of a tidy that dropped too much: the names and numbers
/// to put back.
pub fn tidy_repair(lost: &[String]) -> String {
    format!(
        "That leaves out: {}. Rewrite it again, still compact, with every one of those back in. Add nothing else.\n\nReturn JSON: {{\"description\":\"<the compact description>\"}}",
        lost.join(", ")
    )
}
