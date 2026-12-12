//! The story brief: the whole story, drafted from the interview and worked
//! over with the author in a chat before anything is outlined. Once there
//! is one, building or refining the structure is told it's the agreed
//! story, so the outline divides a settled story into chapters instead of
//! inventing one between the premise and the answers.

use crate::model::message::{Message, Messages, Role};
use serde_json::Value;

use crate::domain::Bible;

use crate::json::{arr_ref, clip, num, or, s};
use crate::model::prompts::StoryContext;

/// How much of the conversation is sent, in characters: a brief runs to
/// about 5K, so the opening request and the last two or three versions.
const HISTORY: usize = 20_000;

/// Said after each of the author's later turns, so a change comes back as
/// the whole brief rather than the change alone.
pub const WHOLE: &str = "(Reply with the whole brief as it stands now, under every heading.)";

/// The brief the author has settled on: the version they chose, else the
/// latest. Empty when there's none.
pub fn current(plan: &Value) -> String {
    let drafts: Vec<String> = arr_ref(&plan["brief"], "messages")
        .iter()
        .filter(|m| s(m, "role") == "assistant" && !s(m, "content").trim().is_empty())
        .map(|m| s(m, "content").trim().to_string())
        .collect();
    let chosen = num(&plan["brief"], "chosen").map(|n| n as usize);
    chosen.and_then(|i| drafts.get(i)).or(drafts.last()).cloned().unwrap_or_default()
}

/// One section of a brief, by its heading: "Premise", "The story".
pub fn section(brief: &str, heading: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut inside = false;
    let starts = |line: &str| HEADINGS.iter().any(|h| line.trim_start().strip_prefix(h).is_some_and(|rest| rest.starts_with(':')));
    for line in brief.lines() {
        if let Some(rest) = line.trim_start().strip_prefix(heading).and_then(|r| r.strip_prefix(':')) {
            inside = true;
            out.push(rest.trim());
        } else if inside && starts(line) {
            break;
        } else if inside {
            out.push(line.trim());
        }
    }
    out.join("\n").trim().to_string()
}

/// The headings of a brief, in order.
pub const HEADINGS: [&str; 7] = ["Logline", "Premise", "The story", "Main characters", "Central conflict", "Ending", "Themes and tone"];

/// The characters and places already in the bible, for the brief to build on.
fn bible_so_far(bible: &Bible) -> String {
    let cast = crate::plan::character::listed(&bible.characters, "");
    let places = crate::plan::character::listed(&bible.locations, "");
    let mut out = String::new();
    if !cast.is_empty() {
        out.push_str(&format!("\nCHARACTERS:\n{}", cast.join("\n")));
    }
    if !places.is_empty() {
        out.push_str(&format!("\nPLACES:\n{}", places.join("\n")));
    }
    if out.is_empty() {
        return out;
    }
    format!(
        "\n\nMY STORY BIBLE SO FAR (use these people and places as they are, by these names; add new ones only where the story needs them):{out}"
    )
}

/// The chat: the book, the interview, the bible so far and the format lead
/// the first message; then the turns, later ones asking for the whole brief
/// again.
pub fn chat_messages(ctx: &StoryContext, bible: &Bible, history: &[Value]) -> Messages {
    let qa = ctx.interview("(left blank)");
    let mut book = format!("PREMISE: {}", or(ctx.premise.trim(), "(none yet)"));
    for (label, v) in [("Genre", &ctx.genre), ("Point of view", &ctx.pov), ("Tense", &ctx.tense)] {
        if !v.trim().is_empty() {
            book.push_str(&format!("\n{label}: {}", v.trim()));
        }
    }
    if let Some(age) = &ctx.age_label {
        book.push_str(&format!("\nA picture book for {age}, about {} spreads.", ctx.spreads.unwrap_or_default()));
    }
    let intro = format!(
        "Help me settle the story of my book before it's outlined.\n\n{book}\n\n\
MY INTERVIEW ANSWERS (what the book is about; weigh these heavily):\n{}{}\n\n\
Write the whole story as a brief, with these headings at the start of their lines:\n\
Logline: the story in one sentence\n\
Premise: who, what they want, what stands in the way and what's at stake, in two or three sentences\n\
The story: what happens from beginning to end in four to six paragraphs, including how it ends\n\
Main characters: one per line, Name: what they want and what stands in their way\n\
Central conflict: the struggle that drives the book, in a sentence or two\n\
Ending: how it ends and what it costs\n\
Themes and tone: a line\n\n\
Build on my answers; where they're silent, make strong choices that fit them. Then, after a blank line, at most one short question about the choice that matters most next. \
When I ask for changes, change only what I ask and keep the rest. Plain English, no markdown.",
        clip(or(qa.trim(), "(none yet)"), 12_000),
        bible_so_far(bible)
    );
    let mut turns = crate::plan::character::trimmed_to(history, HISTORY);
    for (i, t) in turns.iter_mut().enumerate() {
        let said = t.content.clone();
        if i == 0 {
            *t = Message::user(format!("{intro}\n\n{}", said.trim()));
        } else if t.role == Role::User {
            *t = Message::user(format!("{}\n\n{WHOLE}", said.trim()));
        }
    }
    let mut out = vec![Message::system(
        "You are a story developer working with a novelist before their book is outlined. You think about causes, stakes and endings, and you keep to what the author wants.",
    )];
    out.extend(turns);
    out
}

/// A structure prompt (build, refine, spreads, bible) led by the agreed
/// brief when there is one.
pub fn lead(mut messages: Messages, ctx: &StoryContext) -> Messages {
    let brief = &ctx.brief;
    if brief.trim().is_empty() {
        return messages;
    }
    if let Some(last) = messages.last_mut() {
        let rest = last.content.clone();
        *last = Message::user(format!(
            "THE AGREED STORY (settled with the author; tell exactly this story, with its characters, turns and ending, adding only what the structure needs):\n\"\"\"{}\"\"\"\nEvery event, reveal and turn in it, and its ending, must appear in some chapter's summary or beats, as the brief has it: who did what, not softened or changed. Where the brief and the answers below differ, the brief wins.\n\n{rest}",
            brief.trim()
        ));
    }
    messages
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn chat_messages(ctx: &Value, bible: &Value, history: &[Value]) -> Messages {
        super::chat_messages(&serde_json::from_value(ctx.clone()).unwrap(), &Bible::read(bible), history)
    }

    const BRIEF: &str = "Logline: A keeper keeps a light.\nPremise: Jo keeps the light.\nThe council wants it shut.\n\nThe story: She finds letters.\nShe wins.\nMain characters:\nJo: wants the light kept\nEnding: It stays lit.";

    #[test]
    fn the_chosen_version_or_the_latest_is_the_brief() {
        let plan = json!({ "brief": { "messages": [
            { "role": "user", "content": "Draft the story." },
            { "role": "assistant", "content": "First." },
            { "role": "user", "content": "Darker." },
            { "role": "assistant", "content": "Second." },
        ] } });
        assert_eq!(current(&plan), "Second.");
        let mut chosen = plan.clone();
        chosen["brief"]["chosen"] = json!(0);
        assert_eq!(current(&chosen), "First.");
        assert_eq!(current(&json!({})), "");
    }

    #[test]
    fn sections_run_to_the_next_heading() {
        assert_eq!(section(BRIEF, "Premise"), "Jo keeps the light.\nThe council wants it shut.");
        assert_eq!(section(BRIEF, "The story"), "She finds letters.\nShe wins.");
        assert_eq!(section(BRIEF, "Arc"), "");
    }

    #[test]
    fn the_chat_starts_from_the_interview_and_asks_for_the_whole_brief_after() {
        let ctx = json!({ "premise": "A keeper.", "genre": "Literary", "answers": [{ "question": "Who?", "answer": "Jo." }] });
        let h = [
            json!({ "role": "user", "content": "Draft the story." }),
            json!({ "role": "assistant", "content": BRIEF }),
            json!({ "role": "user", "content": "Darker ending." }),
        ];
        let m = chat_messages(&ctx, &json!({}), &h);
        assert!(!m[1].content.clone().contains("STORY BIBLE"));
        assert_eq!(m[0].role, Role::System);
        let first = m[1].content.clone();
        assert!(first.contains("PREMISE: A keeper.\nGenre: Literary"));
        assert!(first.contains("Q: Who?\nA: Jo."));
        assert!(first.contains("Main characters: one per line"));
        assert!(first.ends_with("Draft the story."));
        assert_eq!(m[3].content, format!("Darker ending.\n\n{WHOLE}"));
    }

    #[test]
    fn the_chat_builds_on_the_bible_so_far() {
        let bible = json!({
            "characters": [{ "name": "Jo Bhaer", "role": "the keeper" }, { "name": "Beth", "description": "Her sister, a pianist." }],
            "locations": [{ "name": "The Light", "description": "The lighthouse on the point." }],
        });
        let m = chat_messages(&json!({ "premise": "A keeper." }), &bible, &[json!({ "role": "user", "content": "Draft the story." })]);
        let first = m[1].content.clone();
        assert!(first.contains(
            "MY STORY BIBLE SO FAR (use these people and places as they are, by these names; add new ones only where the story needs them):\nCHARACTERS:\n- Jo Bhaer: the keeper\n- Beth: Her sister, a pianist.\nPLACES:\n- The Light: The lighthouse on the point."
        ));
    }

    #[test]
    fn a_structure_prompt_is_led_by_the_brief() {
        let m = vec![Message::system("s"), Message::user("Outline it.")];
        assert_eq!(lead(m.clone(), &StoryContext::default()), m);
        let led = lead(m, &StoryContext { brief: BRIEF.into(), ..Default::default() });
        let user = led[1].content.clone();
        assert!(user.starts_with("THE AGREED STORY"));
        assert!(user.contains("Logline: A keeper keeps a light."));
        assert!(user.ends_with("Outline it."));
    }
}
