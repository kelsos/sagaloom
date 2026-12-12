//! What the model is told when it writes, so it remembers the book: the
//! whole book (synopsis, bible, the story so far), the plan for the chapter
//! in hand, and the prose around the cursor, then the task.

use crate::domain::Meta;
use crate::domain::lenient;
use crate::model::message::{Message, Messages};
use crate::writing::relevance;
#[cfg(test)]
use serde_json::{Value, json};

use crate::domain::{Bible, Entry, Lore, Outline};
use crate::writing::memory::{self, Recap};

mod bible;
mod fit;
mod request;

pub(crate) use bible::*;
pub use fit::*;
pub use request::*;

fn system_prompt(meta: &Meta, bible: &Bible) -> String {
    let (tone, style) = (&bible.tone, &bible.style_guide);
    let mut lines: Vec<String> = if meta.is_picture() {
        vec![
            "You are Sagaloom, writing a picture book together with its author.".into(),
            "An adult reads these words aloud to a young child, and every spread shares its page with a picture.".into(),
            "Rules:".into(),
            "- A spread is a line or two. Cut any word that isn't pulling its weight.".into(),
            "- Write for the ear: plain words, with a rhythm that is easy to read aloud.".into(),
            "- Leave to the picture what the picture shows; the words tell the other half.".into(),
            "- Close each spread on something that makes the child want to turn the page.".into(),
            "- No moral and no lesson, and never talk down to the child.".into(),
            "- Output only the printed words: no title, notes, stage directions or markdown.".into(),
        ]
    } else {
        vec![
            "You are Sagaloom, writing a novel together with its author.".into(),
            "Your prose should read as if the author wrote it, ready for the page.".into(),
            "Rules:".into(),
            format!("- Point of view: {}. Tense: {}. Hold both throughout.", meta.pov, meta.tense),
            "- Stay true to the Story Bible, the synopsis and every word already written.".into(),
            if bible.fandom.trim().is_empty() {
                String::new()
            } else {
                "- This is fan fiction: where the Story Bible differs from canon, the Story Bible is right.".into()
            },
            if voiced(bible) {
                "- In dialogue, each character speaks as their Voice in the Story Bible says. Match the rhythm and words of the lines they'd say; never reuse those lines.".into()
            } else {
                String::new()
            },
            "- Put the reader in the scene: what is seen, heard and touched, rather than summary or named feelings. Mix long sentences with short ones.".into(),
            "- Skip stock phrases such as \"a testament to\", \"tapestry of\", \"palpable tension\" or \"a breath they didn't know they were holding\".".into(),
            "- Output only the prose: no lead-in such as \"Here is\", and no notes, headings or markdown.".into(),
        ]
    };
    let unit = if meta.is_picture() { "line" } else { "sentence" };
    if !tone.is_empty() {
        lines.push(format!("- The book's tone, which every {unit} must sit inside: {tone}"));
    }
    if !style.is_empty() {
        lines.push(format!("- The author's style notes: {style}"));
    }
    lines.retain(|l| !l.is_empty());
    lines.join("\n")
}

pub(crate) fn tail_words(text: &str, n: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= n { text.trim().to_string() } else { format!("…{}", words[words.len() - n..].join(" ")) }
}

/// About the last `n` words of `text`, as written (paragraph breaks kept),
/// starting from a point that stays put while text is added after it.
///
/// Ollama reuses its work on a prompt up to the first thing that differs.
/// A window that slid with every new word would differ near its start on
/// every request, and all of it would be read again. This one starts at a
/// multiple of `n / 2` words, moved on to the next paragraph (or failing
/// that, sentence) when one starts soon after, so it moves only once every
/// `n / 2` words and holds between `n` and `1.5 n` words meanwhile.
pub(crate) fn anchored_tail(text: &str, n: usize) -> String {
    let text = text.trim_end();
    let starts: Vec<usize> = text
        .char_indices()
        .filter(|&(i, c)| !c.is_whitespace() && (i == 0 || text[..i].ends_with(char::is_whitespace)))
        .map(|(i, _)| i)
        .collect();
    if starts.len() <= n {
        return text.trim_start().to_string();
    }
    let step = (n / 2).max(20);
    let from = (starts.len() - n) / step * step;
    let gap = |w: usize| &text[..starts[w]];
    let paragraph = |w: usize| gap(w).trim_end_matches([' ', '\t']).ends_with('\n');
    let sentence = |w: usize| gap(w).trim_end().ends_with(['.', '!', '?', '”', '"']);
    let at = (from..(from + step / 2).min(starts.len()))
        .find(|&w| paragraph(w))
        .or_else(|| (from..(from + step / 4).min(starts.len())).find(|&w| sentence(w)))
        .unwrap_or(from);
    let tail = &text[starts[at]..];
    if paragraph(at) { tail.to_string() } else { format!("…{tail}") }
}

fn head_words(text: &str, n: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= n { text.trim().to_string() } else { format!("{}…", words[..n].join(" ")) }
}

/// How long a revision should be: about the passage's own length, so a note
/// on one phrase changes that phrase instead of growing a paragraph. Said
/// without a count: given one, small models report how close they came.
const REVISE_LENGTH: &str = "Keep the revision about as long as the passage unless a note asks for more or less, and change only what the notes are about: leave the rest of the wording as it is.";

const QUOTED_WORDS: &str = "Words a note quotes from the passage must not appear in your revision unless that note says to keep them.";

/// The end of a revision request. Small models read a passage after the
/// story's text as more story and carry on from it; repeated last, with its
/// length in words, it reads as something to edit.
fn revise_reminder(req: &WriteRequest) -> String {
    let notes = [&req.notes, &req.instruction].into_iter().find(|n| !n.trim().is_empty()).map_or("Improve this passage.", |n| n.as_str());
    let words = req.selection.split_whitespace().count();
    format!(
        "You are editing, not continuing: give back only the passage, changed as the notes ask, and stop where it stops. It is {words} words long; your revision should be {} to {} words unless a note asks for more or less.\n\nThe passage:\n{}\n\nThe notes to apply to it:\n{notes}",
        words.saturating_sub(3).max(1),
        words + 5,
        req.selection
    )
}

/// The end of a request for other wordings of a passage: like
/// [`revise_reminder`], so the versions reword the passage instead of going on.
fn variants_reminder(req: &WriteRequest) -> String {
    let words = req.selection.split_whitespace().count();
    format!(
        "You are rewording, not continuing: each version is the passage said another way, {} to {} words long, and stops where the passage stops.\n\nThe passage:\n{}",
        words.saturating_sub(3).max(1),
        words * 2 + 4,
        req.selection
    )
}

const SPLICE_RULE: &str = "HOW IT FITS: what you write replaces only the passage and goes in exactly as written, between the text just before and the text just after. Repeat no words from either side. Match their grammar, capitals and punctuation so it all reads as one: if the passage starts mid-sentence, carry that sentence on without a new subject; if it ends mid-sentence, leave off the full stop.";

/// What the bible is focused on: the chapter's plan, the chapter so far,
/// the start of the text after the cursor and the author's direction.
pub fn scene_text(req: &WriteRequest) -> String {
    let plan = req.chapter.as_ref().map(|c| [c.title.as_str(), &c.summary, &c.beats.join("\n")].join("\n")).unwrap_or_default();
    [
        plan.as_str(),
        // The whole chapter so far, not just the prose sent: who it has
        // named stays in the bible for the rest of the chapter, so the
        // bible, and the prompt after it, changes only when someone new
        // comes in.
        &req.prior,
        &req.selection,
        &head_words(&req.following, 120),
        &req.instruction,
        &req.notes,
    ]
    .join("\n")
}

/// The task for a picture book's spread.
fn spread_task(req: &WriteRequest, unit_words: u32, direction: &str) -> String {
    if !req.prior.is_empty() {
        format!(
            "# TASK\nFinish this spread. A whole spread has about {unit_words} words, so add only what's missing, often a single line, and don't start the next spread. {direction}"
        )
    } else {
        format!(
            "# TASK\nWrite this spread's text: about {unit_words} words, and fewer is better. Close on something that makes the child turn the page. Output only the printed words. {direction}"
        )
    }
}

/// The passage, the notes and the task for a revision.
fn revise_task(req: &WriteRequest) -> String {
    let notes = if !req.notes.is_empty() {
        req.notes.as_str()
    } else if !req.instruction.is_empty() {
        req.instruction.as_str()
    } else {
        "Improve this passage."
    };
    let selection = &req.selection;
    let note_block = format!("# THE AUTHOR'S NOTES\n{notes}");
    if !req.previous_attempt.is_empty() {
        format!(
            "# THE PASSAGE AS WRITTEN\n{selection}\n\n# YOUR LAST REVISION\n{}\n\n{note_block}\n\n# TASK\nWrite a new revision for the author's latest notes. Keep what worked in your last attempt and change only what the notes point at; it must still join the text around it. {REVISE_LENGTH} Output only the revised passage, with no commentary or list of changes.",
            req.previous_attempt
        )
    } else {
        format!(
            "# THE PASSAGE\n{selection}\n\n{note_block}\n\n# TASK\nWrite the passage again with the notes applied: one passage, not a continuation. Answer every note. The notes are the author's: follow them exactly, even where you would have done it differently. Keep the plot facts and the join with the surrounding text unless a note says to change them, and write in the author's voice. {REVISE_LENGTH} {QUOTED_WORDS} Output only the revised passage, with no commentary."
        )
    }
}

/// The chapter's block: its plan, point of view, time, threads and arcs.
fn chapter_block(ch: &ChapterPlan, picture: bool) -> String {
    let beats = if ch.beats.is_empty() {
        String::new()
    } else {
        format!("\nBeats to hit:\n{}", ch.beats.iter().map(|b| format!("- {b}")).collect::<Vec<_>>().join("\n"))
    };
    let art = if picture && !ch.art.is_empty() {
        format!("\nThe picture shows: {}\nLeave that to the picture; the words tell something else.", ch.art)
    } else {
        String::new()
    };
    let pov = ch.pov.trim();
    let pov = if pov.is_empty() || picture {
        String::new()
    } else {
        format!(
            "\nPoint of view: {pov}. Tell it from inside {pov} alone: what others think or feel shows only in what {pov} sees and hears."
        )
    };
    let when = ch.when.trim();
    let when = if when.is_empty() { String::new() } else { format!("\nWhen: {}.", when.trim_end_matches('.')) };
    format!(
        "# CURRENT {}: {}\n{}{beats}{pov}{when}{}{}{art}",
        if picture { "SPREAD" } else { "CHAPTER" },
        ch.title,
        ch.summary,
        threads_line(&ch.threads),
        arcs_line(&ch.arcs),
    )
}

/// The full message list for a generation: the system prompt, then one user
/// message carrying all three context layers.
pub fn write_messages(req: &WriteRequest, ctx: &WriteCtx) -> Messages {
    let (meta, bible) = (&req.meta, &req.bible);
    let picture = meta.is_picture();
    let instruction = req.instruction.as_str();
    let mut parts: Vec<String> = Vec::new();

    parts.push(if picture {
        format!(
            "# BOOK\nTitle: {}\nA picture book, written spread by spread: each spread is a pair of facing pages with one illustration and a sentence or two.",
            meta.title.clone()
        )
    } else {
        let g = meta.genre.clone();
        format!("# BOOK\nTitle: {}\nGenre: {}", meta.title, if g.is_empty() { "unspecified".into() } else { g })
    });
    let synopsis = meta.synopsis.clone();
    if !synopsis.is_empty() {
        parts.push(format!("Synopsis: {synopsis}"));
    }
    if let Some(canon) = canon_block(bible) {
        parts.push(format!("# FAN FICTION\n{canon}"));
    }
    let story = if ctx.include_summary && ctx.summary_words > 0 { story_so_far(req, ctx.summary_words) } else { String::new() };
    if !story.trim().is_empty() {
        parts.push(format!("# STORY SO FAR\n{story}"));
    }
    let refrain = &bible.refrain;
    if picture && !refrain.is_empty() {
        parts.push(format!("# THE REFRAIN\nA line the book keeps coming back to: \"{refrain}\""));
    }
    if let Some(ch) = &req.chapter {
        parts.push(chapter_block(ch, picture));
    }
    // People the bible holds back for a later chapter are left unnamed,
    // since naming them is what brings them in. But a synopsis or story so
    // far that names them already has, so then the model is told to wait.
    let ahead = relevance::named_ahead(&bible.not_yet, &format!("{synopsis}\n{story}"));
    if !ahead.is_empty() {
        let who: Vec<String> = ahead.iter().map(|n| format!("- {} (first appears in “{}”)", n.name, n.enters)).collect();
        parts.push(format!(
            "# NOT IN THE STORY YET\nNamed above, but they haven't come into the story by this {}. Keep them out of it.\n{}",
            if picture { "spread" } else { "chapter" },
            who.join("\n")
        ));
    }
    // The bible is focused on who and what the chapter names, so it changes
    // as the chapter does. Ollama reuses its work on a prompt up to the
    // first change, so it comes after what stays put (the book, the story
    // so far, the chapter's plan) and just before the text it's for.
    if ctx.include_bible {
        let bb = bible_block(bible);
        if !bb.is_empty() {
            parts.push(format!("# STORY BIBLE\n{bb}"));
        }
    }
    if !req.passages.is_empty() {
        let lines: Vec<String> = req.passages.iter().map(|p| format!("- (from “{}”) {}", p.chapter, p.text)).collect();
        parts.push(format!(
            "# FROM EARLIER CHAPTERS (details this scene calls back to; already happened, so keep to them and don't retell them)\n{}",
            lines.join("\n")
        ));
    }
    if !req.prior.is_empty() {
        let tail = anchored_tail(&req.prior, ctx.local_words);
        // A long chapter's start is past the prose sent: its stretch recaps
        // stand in for it, so the scene still knows what happened there.
        let unsent = req.prior.split_whitespace().count() - tail.split_whitespace().count();
        let earlier = memory::earlier_in_chapter(&req.prior, &req.chapter_parts, unsent);
        if !earlier.is_empty() {
            parts.push(format!("# EARLIER IN THIS CHAPTER (already happened; build on it, don't tell it again)\n{}", earlier.join(" ")));
        }
        parts.push(format!("# THE TEXT JUST BEFORE (don't repeat it)\n{tail}"));
    }
    if req.action.splices() && !req.following.is_empty() {
        parts.push(format!("# THE TEXT JUST AFTER (don't repeat it)\n{}", head_words(&req.following, 120)));
    }

    let direction = if instruction.is_empty() { String::new() } else { format!("Author's direction: {instruction}") };
    let selection = &req.selection;
    let task = match req.action {
        Action::Continue if picture => spread_task(req, meta.unit_words(), &direction),
        Action::Continue => format!(
            "# TASK\nPick up exactly where the text above stops and write the next 200 to 400 words, moving toward the chapter's beats. {direction}"
        ),
        Action::Rewrite => format!(
            "# THE PASSAGE\n{selection}\n\n# TASK\nRewrite the passage. {} Output only the new passage.",
            if instruction.is_empty() {
                "Make it read better without changing what happens or how it joins the text around it."
            } else {
                instruction
            }
        ),
        Action::Expand => format!(
            "# THE PASSAGE\n{selection}\n\n# TASK\nGive the passage more room: more of what can be seen, heard and felt, and more of what goes on inside, with the same events. {instruction} Output only the longer passage."
        ),
        Action::Revise => revise_task(req),
        Action::Variants => format!(
            "# THE PASSAGE\n{selection}\n\n# TASK\nRewrite the passage three different ways, for the author to choose from. Each keeps its meaning and its place in the text; each tries something different: its rhythm, its words, what it puts first. {instruction}\nEach version follows HOW IT FITS below on its own.\n\nReturn JSON: {{\"versions\":[\"...\",\"...\",\"...\"]}}"
        ),
        Action::Describe => format!(
            "# TASK\nWrite a passage of description to go in at the cursor. {} Output only the prose.",
            if instruction.is_empty() { "Describe where the scene is, or someone in it, in close detail." } else { instruction }
        ),
        // Everything above is what a continuation is sent, so the model has
        // already read it: only this task is new.
        Action::WhatIf => format!(
            "# TASK\nDon't write the next part yet. Offer three different directions the story could take from where the text above ends, each one that would surprise a reader but still fits the chapter's beats, the open plot threads and where the characters stand. Make them truly different from one another: not three versions of one idea. For each, a short title of three to six words and two sentences on what happens. {direction}\n\nReturn JSON: {{\"directions\":[{{\"title\":\"...\",\"what\":\"...\"}}]}}"
        ),
        Action::Other => format!("# TASK\n{}", if instruction.is_empty() { "Continue." } else { instruction }),
    };
    parts.push(task);
    if req.action.splices() {
        parts.push(SPLICE_RULE.into());
    }
    match req.action {
        Action::Revise => parts.push(revise_reminder(req)),
        Action::Variants => parts.push(variants_reminder(req)),
        _ => {}
    }
    vec![Message::system(system_prompt(meta, bible)), Message::user(parts.join("\n\n"))]
}

#[cfg(test)]
mod tests;
