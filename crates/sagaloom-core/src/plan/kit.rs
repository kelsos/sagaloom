//! The submission kit's material (the outline, the arcs and the story so
//! far, not every chapter's text) and the check of what came back for
//! names the book never uses.

use std::sync::LazyLock;

use crate::domain::{Bible, Entry, Outline};
use crate::json::{clip, or};

/// What a submission kit is written from: each chapter's title and summary,
/// where the main characters end up, the plot threads and the story so far.
pub fn kit_material(outline: &Outline, bible: &Bible) -> String {
    let chapters: Vec<String> = outline
        .chapters
        .iter()
        .enumerate()
        .map(|(i, c)| format!("{}. {}: {}", i + 1, or(&c.title, "Untitled"), c.summary.trim()))
        .collect();
    let last_step =
        |c: &Entry| outline.chapters.iter().rev().map(|ch| c.arc_step(&ch.id).trim()).find(|t| !t.is_empty()).map(str::to_string);
    let cast: Vec<String> = bible
        .characters
        .iter()
        .filter(|c| !c.name.trim().is_empty())
        .take(8)
        .map(|c| {
            let mut line = format!("- {}: {}", c.name.trim(), clip(&c.description, 240));
            if !c.arc.trim().is_empty() {
                line.push_str(&format!(" Arc: {}", c.arc.trim()));
            }
            if let Some(step) = last_step(c) {
                line.push_str(&format!(" By the end: {step}"));
            }
            line
        })
        .collect();
    let threads: Vec<String> = bible.threads.iter().filter(|t| !t.name.trim().is_empty()).map(|t| format!("- {}", t.name.trim())).collect();
    let mut parts = vec![format!("CHAPTERS:\n{}", chapters.join("\n"))];
    if !cast.is_empty() {
        parts.push(format!("CHARACTERS:\n{}", cast.join("\n")));
    }
    if !threads.is_empty() {
        parts.push(format!("PLOT THREADS:\n{}", threads.join("\n")));
    }
    let summary = &bible.running_summary;
    if !summary.trim().is_empty() {
        parts.push(format!("THE STORY SO FAR: {}", summary.trim()));
    }
    parts.join("\n\n")
}

/// A sentence that names other books: a query letter's comparable titles,
/// which a model sometimes fills in though they're the author's to choose.
pub static COMPS: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"(?i)\b(?:fans of|readers of|readers who|comparable|comp titles|in the vein of|reminiscent of|similar to|will appeal to|sits alongside)\b|\bby\s+\p{Lu}\p{L}+\s+\p{Lu}\p{L}+",
    )
    .unwrap()
});

/// Capitalised words in `piece` the book never uses, in its chapters, bible
/// or outline: a name the model made up. Sentence starts are left alone, and
/// so are sentences naming other books (titles and their authors).
pub fn strangers(piece: &str, book: &str) -> Vec<String> {
    let book = book.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for sentence in crate::plan::bible::sentences(piece).into_iter().filter(|s| !COMPS.is_match(s)) {
        for word in sentence.split_whitespace().skip(1) {
            let w = word.trim_matches(|c: char| !c.is_alphanumeric()).trim_end_matches("’s").trim_end_matches("'s");
            let named = w.chars().next().is_some_and(char::is_uppercase) && w.chars().count() > 2 && !w.contains('[');
            if named && !book.contains(&w.to_lowercase()) && !out.iter().any(|o| o == w) {
                out.push(w.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_in_comparable_titles_are_not_strangers() {
        let book = "Jo keeps the lighthouse. Laurie brings the council's letter.";
        let query =
            "Jo keeps the light against the Harbour Board. It will appeal to readers of The Ocean at the End of the Lane by Neil Gaiman.";
        assert_eq!(strangers(query, book), ["Harbour", "Board"]);
        assert!(strangers("Fans of Little Women will know Meg.", book).is_empty());
    }
}
