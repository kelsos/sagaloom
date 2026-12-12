//! The submission kit and names for the setting.

use super::*;

/// The fewest words each piece of a submission kit should have: one that
/// comes back much shorter is asked for again, once.
pub const KIT_MIN_WORDS: [(&str, usize); 3] = [("synopsis", 300), ("blurb", 90), ("query", 200)];

/// What each piece of a submission kit is, for the prompt.
pub const KIT_PIECES: [(&str, &str); 3] = [
    (
        "synopsis",
        "a one-page synopsis for an agent or editor, in third person and present tense: first a paragraph introducing the main character, what they want and what stands in their way; then one paragraph for each chapter above, in order, of two or three sentences on what happens and what the main character chooses; then a last paragraph on how it ends and how they have changed. Tell the whole story, the ending too. No hype and no questions. Separate the paragraphs with a blank line.",
    ),
    (
        "blurb",
        "a back-cover blurb for readers: 120 to 180 words, present tense, the main character, what they want, what stands in their way and what they stand to lose. Don't give away the ending. End on the stakes or a question that makes someone want to read it.",
    ),
    (
        "query",
        "a query letter to a literary agent: a one-sentence hook, two short paragraphs pitching the story (the main character, the conflict, the stakes, not the ending), then one paragraph giving the title, genre and word count. Write [comparable titles] and [a line about the author] where those go: they are the author's to fill in. 250 to 350 words, no greeting or sign-off.",
    ),
];

/// One piece of a submission kit, from what the book already knows about
/// itself: the outline's summaries, where the characters end up, the plot
/// threads and the story so far. `piece` is one of [`KIT_PIECES`].
pub fn kit_messages(meta: &Meta, piece: &str, material: &str, words: usize) -> Messages {
    let what = KIT_PIECES.iter().find(|(p, _)| *p == piece).map_or("", |(_, w)| w);
    let user = tpl(
        r#"BOOK: ${title}. Genre: ${genre}. About ${words} words.
${premise}
${material}

Write ${what}
Use only what is above: don't invent characters, places or events the book doesn't have.

Return JSON: {"text":"..."}"#,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("genre", or(&meta.genre, "fiction")),
            ("words", &words.to_string()),
            ("premise", &if meta.premise.trim().is_empty() { String::new() } else { format!("Premise: {}", meta.premise.trim()) }),
            ("material", material),
            ("what", what),
        ],
    );
    vec![
        Message::system("You are a publishing professional who writes clear, compelling pitch copy for novels. Respond with JSON only."),
        Message::user(user),
    ]
}

/// Names for a new character or place that fit the book's setting and
/// don't sound like the ones it has.
pub fn names_messages(meta: &Meta, bible: &Bible, kind: &str, wanted: &str, taken: &[String]) -> Messages {
    let setting = [meta.genre.clone(), meta.premise.clone(), bible.fandom.trim().to_string(), clip(&bible.tone, 300)]
        .into_iter()
        .filter(|x| !x.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let what = if kind == "place" { "places" } else { "characters" };
    let wanted = if wanted.trim().is_empty() { String::new() } else { format!("\nThe new one is: {}", wanted.trim()) };
    let user = tpl(
        r#"BOOK: ${title}.
${setting}

NAMES THE BOOK ALREADY HAS: ${taken}
${wanted}

Suggest twelve names for new ${what} in this book: names that belong in its setting, time and culture as the names it has do. Make each one look and sound unlike the names it already has, so readers never mix them up: a different first letter, a different sound, a different length. Give only names, no explanations.

Return JSON: {"names":["...","..."]}"#,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("setting", &setting),
            ("taken", &if taken.is_empty() { "(none yet)".to_string() } else { taken.join(", ") }),
            ("wanted", &wanted),
            ("what", what),
        ],
    );
    vec![Message::system("You name characters and places for novelists. Respond with JSON only."), Message::user(user)]
}
