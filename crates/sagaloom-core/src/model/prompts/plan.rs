//! Planning: the outline and its refinement, the interview, picture-book spreads, the visual bible, the bible seed and page design.

use super::*;

pub fn outline_messages(b: &StoryContext) -> Messages {
    let qa = b.interview("(left open: your call)");
    let user = tpl(
        r#"# THE IDEA
${premise}
Genre: ${genre}. Point of view: ${pov}. Tense: ${tense}.

# WHAT THE AUTHOR SAID IN THE INTERVIEW
${qa}

# TASK
Outline this book. The idea gives the setting; the interview gives the story. Build the chapters from the people, secrets and turns the author named, and give every one of them a place. Where the idea and the interview pull different ways, follow the interview.
- synopsis: one paragraph telling the story the interview describes.
- acts: four, each named for what happens in it ("Salt in the Wells", "The Long Crossing"), never "Act I".
- chapters: 12 to 20, in story order, each caused by what came before. Each has a title, a summary of two or three sentences, three to five beats (events, in the order they happen) and its act, 1 to 4.

Return JSON shaped like this:
{"synopsis":"...","acts":[{"n":1,"title":"..."},{"n":2,"title":"..."},{"n":3,"title":"..."},{"n":4,"title":"..."}],"chapters":[{"title":"...","summary":"...","beats":["..."],"act":1}]}"#,
        &[
            ("premise", &b.premise),
            ("genre", or(&b.genre, "unspecified")),
            ("pov", &b.pov),
            ("tense", &b.tense),
            ("qa", or(&qa, "(no answers yet: make bold choices of your own)")),
        ],
    );
    vec![
        Message::system(
            "You plan novels with their authors. A good outline is a chain: every chapter happens because of the one before it, and the book turns in four acts. Respond with JSON only.",
        ),
        Message::user(user),
    ]
}

pub fn refine_outline_messages(b: &StoryContext) -> Messages {
    let current = b.current_outline.clone().unwrap_or_default();
    let chapters = &current.chapters;
    let act_lines = current
        .acts
        .iter()
        .enumerate()
        .map(|(i, a)| format!("Act {}: {}", i + 1, or(&a.subtitle, &a.title)))
        .collect::<Vec<_>>()
        .join("\n");
    let ch_lines = chapters
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let sum = &c.summary;
            format!("{}. {}{}", i + 1, c.title, if sum.is_empty() { String::new() } else { format!(": {sum}") })
        })
        .collect::<Vec<_>>()
        .join("\n");
    let qa = b.interview("");
    let synopsis = b.synopsis.clone();
    let target = b.target_chapters.filter(|n| *n > 0).map(|n| n.to_string()).unwrap_or_default();
    let user = tpl(
        r#"# THE IDEA
${premise}
Genre: ${genre}. Point of view: ${pov}. Tense: ${tense}.
${synopsis}${qa}
# THE ACTS
${acts}

# THE OUTLINE NOW (${count} chapters)
${chapters}

# WHAT TO CHANGE (the author's notes)
${notes}
${target}
# TASK
Revise the outline so it does everything the notes ask: move, split, merge, add, cut or re-pace chapters.
- A chapter the notes don't reach keeps its title and summary word for word.
- Keep cause and effect in order. Keep four acts unless the notes change that.
- Each chapter has a title, a summary of two or three sentences, three to five beats and its act, 1 to 4.
- A title is only words: "Salt in the Wells", never "3. Salt in the Wells".

Return JSON shaped like this:
{"acts":[{"n":1,"title":"..."},{"n":2,"title":"..."},{"n":3,"title":"..."},{"n":4,"title":"..."}],"chapters":[{"title":"...","summary":"...","beats":["..."],"act":1}]}"#,
        &[
            ("premise", &b.premise),
            ("genre", or(&b.genre, "unspecified")),
            ("pov", &b.pov),
            ("tense", &b.tense),
            ("synopsis", &if synopsis.is_empty() { String::new() } else { format!("Synopsis: {synopsis}\n") }),
            ("acts", or(&act_lines, "(none)")),
            ("count", &chapters.len().to_string()),
            ("chapters", or(&ch_lines, "(none)")),
            (
                "qa",
                &if qa.is_empty() {
                    String::new()
                } else {
                    format!("\n# WHAT THE AUTHOR SAID IN THE INTERVIEW (the revision must still agree with it)\n{qa}\n")
                },
            ),
            ("notes", &b.notes),
            ("target", &if target.is_empty() { String::new() } else { format!("Aim for about {target} chapters.\n") }),
        ],
    );
    vec![
        Message::system(
            "You revise a novel's outline from its author's notes. You change what the notes reach and leave the rest as it is; no thread already planned is lost. Respond with JSON only.",
        ),
        Message::user(user),
    ]
}

/// The next interview turn: note what the latest answer settled, say it
/// back, and ask about one of the `open` areas, offering answers to pick.
pub fn next_question_messages(b: &StoryContext, kind: &Kind, areas: &[Area], open: &[&str]) -> Messages {
    let last_user = b.transcript.iter().rposition(|m| m["role"] == "user");
    let answered = interview::has_new_answer(&b.transcript);
    let convo = b
        .transcript
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let who = if s(m, "role") == "user" {
                if answered && Some(i) == last_user { "AUTHOR (latest answer)" } else { "AUTHOR" }
            } else {
                "YOU"
            };
            let p = interview::area_of(&s(m, "probing"), areas).map(|a| format!(" [{}]", a.id)).unwrap_or_default();
            format!("{who}{p}: {}", s(m, "content"))
        })
        .collect::<Vec<_>>()
        .join("\n");
    let notes = interview::notes(&b.transcript, areas);
    let settled = interview::settled(&b.transcript, areas);
    let plan_needs = areas
        .iter()
        .map(|a| {
            let facts: Vec<String> = notes.iter().filter(|n| n.area == a.id).map(|n| format!("  - {}", n.fact)).collect();
            let state = if open.contains(&a.id) {
                "open"
            } else if settled.contains(a.id) {
                "settled"
            } else {
                "set aside for now"
            };
            format!("- {} ({state}): {}{}", a.id, a.needs, if facts.is_empty() { String::new() } else { format!("\n{}", facts.join("\n")) })
        })
        .collect::<Vec<_>>()
        .join("\n");
    let picture = kind.id == "picture";
    let kind_line = if picture {
        "Kind: picture book.".to_string()
    } else {
        format!("Genre: {}. Point of view: {}. Tense: {}.", or(&b.genre, "unspecified"), b.pov.clone(), b.tense.clone())
    };
    let picture_note =
        if picture { "- The pictures carry half of this book: ask about what they show as readily as about the words.\n" } else { "" };
    // Small models note the whole transcript again unless the answer to
    // read stands on its own, apart from the ones already noted.
    let latest = if answered {
        let n = b.transcript.len();
        let asked =
            n.checked_sub(2).map(|i| &b.transcript[i]).filter(|m| m["role"] == "assistant").map(|m| s(m, "content")).unwrap_or_default();
        format!("\n# THE ANSWER TO NOTE NOW\nYOU asked: {}\nAUTHOR: {}\n", or(&asked, "(no question)"), s(&b.transcript[n - 1], "content"))
    } else {
        String::new()
    };
    let notes_step = if answered {
        r#"1. "noted": what THE ANSWER TO NOTE NOW settled, and only that answer: earlier answers are already in the notes above, so never note them again. Short facts in the author's own names and words, each filed by what it's about, not by the question: if you asked what goes wrong and they told you who the hero is, that fact goes under the hero's area. Only what they said; a shrug or "I don't know" settles nothing, so the list is empty. If they answered "You decide", pick the option you offered that serves the story best and note it as settled.
2. "readBack": that answer said back in one plain sentence, so they can see it landed ("So Jo writes to get out of the garret."). Empty if nothing was settled."#
    } else {
        r#"1. "noted": empty: nothing has been answered yet.
2. "readBack": empty."#
    };
    let user = tpl(
        r#"# THE IDEA
${premise}
${kindLine}

# THE INTERVIEW SO FAR
${convo}

# WHAT THE PLAN NEEDS, AND WHAT'S SETTLED
${needs}
${latest}
# TASK
${notesStep}
3. "question": the one question that would help the plan most, about an open area: ${open}. Skip any area your notes above just settled. Build it from the author's own names and details; never ask what's settled, and never repeat a question already asked. Keep it short enough to answer in a line or two.
4. "area": that area's id.
5. "options": two or three short answers the author might give, each a different direction and concrete enough to plan from, grown from what they've told you. They're offered to pick from or to spark their own, so make them worth choosing.
${pictureNote}
Return JSON: {"noted":[{"area":"...","fact":"..."}],"readBack":"...","question":"...","area":"...","options":["...","..."]}"#,
        &[
            ("premise", or(&b.premise, "(not given yet)")),
            ("kindLine", &kind_line),
            ("convo", or(&convo, "(nothing yet: this is the first question)")),
            ("needs", &plan_needs),
            ("latest", &latest),
            ("notesStep", notes_step),
            ("open", &open.join(", ")),
            ("pictureNote", picture_note),
        ],
    );
    let system = if picture {
        "You help an author find the picture book they mean to make: one an adult reads aloud to a small child in one sitting, where the page turn does the work. You keep notes on what they've settled, ask one short, friendly question at a time about what's still open, and offer a few answers to choose from. Respond with JSON only."
    } else {
        "You help an author find the book they mean to write, as an editor would before there is any plan. You keep notes on what they've settled, ask one specific question at a time about what's still open, and offer a few answers to choose from. You get to know the whole idea before going deep on any part. Respond with JSON only."
    };
    vec![Message::system(system), Message::user(user)]
}

pub fn spread_plan_messages(b: &StoryContext, spreads: u32, words: u32) -> Messages {
    let qa = b.interview("");
    let user = tpl(
        r#"# THE IDEA
${premise}

# WHAT THE AUTHOR SAID IN THE INTERVIEW
${qa}

# THE FORMAT
${ageLabel}: ${spreads} spreads exactly, with around ${words} words on each. Some can be a single line; let at least one be nearly wordless.

# TASK
Lay out this picture book spread by spread.
- The idea is the world; the interview says what the book is about.
- Every spread leaves the reader wanting the next one.
- The picture shows what the words leave out, and the words never describe the picture.
- If the interview suggests a line to repeat, make it the refrain and bring it back changed on the last spread.
- Use words a child can hear once and say back. Read each line aloud in your head.
- The last spread lands a feeling, not a lesson.

For each spread:
- title: a working label of two or three words for the author; it is never printed.
- text: the words printed on the page.
- art: one plain sentence on what the picture shows.

Return JSON:
{"refrain":"...","synopsis":"one or two sentences","spreads":[{"n":1,"title":"...","text":"...","art":"..."}]}"#,
        &[
            ("premise", or(&b.premise, "(none given)")),
            ("qa", or(&qa, "(nothing yet)")),
            ("ageLabel", or(b.age_label.as_deref().unwrap_or(""), "Picture book")),
            ("spreads", &spreads.to_string()),
            ("words", &words.to_string()),
        ],
    );
    vec![
        Message::system(
            "You plan picture books spread by spread. The pictures show what the words leave out, each spread makes the reader want the next, and a refrain gives a child something to say along with. Respond with JSON only.",
        ),
        Message::user(user),
    ]
}

pub fn visual_bible_messages(b: &StoryContext) -> Messages {
    let qa = b.interview("");
    let names = b.characters.iter().filter(|n| !n.trim().is_empty()).cloned().collect::<Vec<_>>().join(", ");
    let brief = b.brief.clone();
    let user = tpl(
        r#"# THE IDEA
${premise}
${qa}
# THE CHARACTERS
${names}
${brief}
# TASK
Decide how this book looks, so every picture in it belongs to the same book.
- style: one line naming the medium, the line and the mood, repeated on every illustration. Make it something an artist can paint, such as "gouache with chalky edges, cool dawn colours, figures small under big skies".
- palette: four or five colours that keep coming back, by name.
- characters: for each, 15 to 25 words on how they look, keeping only what an artist can draw and what never changes: age or species, build, hair, and anything they're never seen without. Nothing they feel or do.

Return JSON:
{"style":"...","palette":["..."],"characters":[{"name":"...","look":"..."}]}"#,
        &[
            ("premise", or(&b.premise, "(none)")),
            ("qa", &if qa.is_empty() { String::new() } else { format!("\n# WHAT THE AUTHOR SAID IN THE INTERVIEW\n{qa}\n") }),
            ("names", or(&names, "(none named yet)")),
            ("brief", &if brief.is_empty() { String::new() } else { format!("\n# WHAT THE AUTHOR WANTS\n{brief}\n") }),
        ],
    );
    vec![
        Message::system(
            "You art-direct picture books. You describe each character so exactly that two illustrators would draw the same one. Respond with JSON only.",
        ),
        Message::user(user),
    ]
}

pub fn bible_seed_messages(b: &StoryContext) -> Messages {
    let qa = b.interview("");
    let user = tpl(
        r#"# THE IDEA
${premise}
Genre: ${genre}
Synopsis: ${synopsis}

# WHAT THE AUTHOR SAID IN THE INTERVIEW
${qa}

# TASK
Build the story bible from this plan.
- characters: everyone named or clearly implied. For each, the others who matter to them and what they are to each other: family, debts, loyalties, grudges, what one wants from the other.
- locations: every place the story uses.
- lore: the rules the world runs on (how its magic, technology, law or custom works, and what that costs). Leave it empty for a book with none.
- Where the plan says nothing, fill in what fits it.
- styleGuide: one or two sentences on how the prose should read.

Return JSON shaped like this:
{"characters":[{"name":"...","role":"protagonist|antagonist|supporting","description":"...","arc":"...","relationships":[{"with":"another character's name","is":"what they are to each other"}]}],"locations":[{"name":"...","description":"..."}],"lore":[{"name":"...","description":"..."}],"themes":["..."],"styleGuide":"..."}"#,
        &[("premise", &b.premise), ("genre", &b.genre), ("synopsis", &b.synopsis), ("qa", &qa)],
    );
    vec![Message::system("You turn an author's planning notes into a story bible. Respond with JSON only."), Message::user(user)]
}

/// Ask the model to design the book's pages from its genre, tone and themes,
/// plus the author's optional brief.
pub fn design_messages(meta: &Meta, bible: &Bible, brief: &str) -> Messages {
    let cat = crate::design::catalog();
    let list = |key: &str, line: &dyn Fn(&Value) -> String, sep: &str| arr_ref(&cat, key).iter().map(line).collect::<Vec<_>>().join(sep);
    let fonts = list("fonts", &|f| format!("{} ({}, {})", s(f, "id"), s(f, "label"), s(f, "kind")), ", ");
    let trims = list("trims", &|t| format!("{} ({})", s(t, "id"), s(t, "label")), ", ");
    let presets = list("presets", &|p| format!("  {}: {}", s(p, "id"), s(p, "hint")), "\n");
    let themes = bible.themes.join(", ");
    let brief = brief.trim();
    let user = tpl(
        r##"# THE BOOK
Title: ${title}
Author: ${author}
Genre: ${genre}
Idea: ${premise}
Tone: ${tone}
Themes: ${themes}
${brief}
# THE CHOICES (use only these values)
- trim: ${trims}
- font: ${fonts}
- align: justify | left
- firstLine: plain | smallcaps | dropcap | raised
- openerStyle: classic | modern | ornament | rule | plain
- numbering: arabic | roman | words | none
- runningHead: none | title | chapter | title-chapter | author-title
- folio: none | bottom-center | bottom-outer | top-outer
- texture: none | paper | linen | vignette
- closestPreset, the named look yours is nearest to:
${presets}

# TASK
Set the pages of this book for print.
- size is in points, 9 to 14. leading is the line height as a multiple, 1.2 to 2.0.
- indent is the first-line indent in em, 0 to 3. If it is 0, set spacing above 0 so paragraphs still separate.
- margins are in inches. inner sits at the spine and is the widest.
- tint is the paper and ink the text, both as #rrggbb. Off-white paper and dark ink, unless the book's mood asks for something else.
- Fit the mood: a cosy mystery isn't set like a thriller, and an illustrated book wants wider outer margins.
- rationale: two short, plain sentences on why this suits the book.

Return JSON shaped like this:
{"closestPreset":"classic","trim":"6x9","font":"garamond","size":11,"leading":1.45,"align":"justify","indent":1,"spacing":0,"firstLine":"smallcaps","openerStyle":"classic","numbering":"words","ornament":"❧","sceneBreak":"* * *","runningHead":"title-chapter","folio":"bottom-outer","margins":{"top":0.75,"bottom":0.9,"inner":0.95,"outer":0.7},"tint":"#f8f4ec","ink":"#24201b","accent":"#7d5a36","texture":"paper","rationale":"..."}"##,
        &[
            ("title", or(&meta.title, "Untitled")),
            ("author", or(&meta.author, "unknown")),
            ("genre", or(&meta.genre, "unspecified")),
            ("premise", or(&meta.premise, "(none)")),
            ("tone", or(&bible.tone, "(none)")),
            ("themes", or(&themes, "(none)")),
            ("brief", &if brief.is_empty() { String::new() } else { format!("\n# WHAT THE AUTHOR WANTS\n{brief}\n") }),
            ("trims", &trims),
            ("fonts", &fonts),
            ("presets", &presets),
        ],
    );
    vec![
        Message::system(
            "You design book interiors for print: trim, type and spacing chosen to suit the book in front of you. Respond with JSON only.",
        ),
        Message::user(user),
    ]
}
