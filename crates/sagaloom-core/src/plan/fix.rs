//! Fixing a suggestion the author mostly likes ("Laurie isn't here yet"):
//! the model lists only what to change, each as an exact piece of the draft
//! and what goes there instead, and those changes are made here. Whatever
//! the model doesn't name stays word for word, which a model asked to copy
//! the draft out again doesn't manage: it polishes and runs on.

use crate::domain::Chapter;
use crate::model::answers::Fixes;
use crate::model::message::Message;
use crate::model::prompts::Messages;

/// The request: the chapter it's for, the text the draft follows, the
/// draft, and the author's notes.
pub fn messages(chapter: &Chapter, before: &str, draft: &str, notes: &str) -> Messages {
    let mut parts = vec![format!("# CURRENT CHAPTER: {}\n{}", chapter.title, chapter.summary).trim().to_string()];
    let before = crate::writing::context::tail_words(before, 200);
    if !before.trim().is_empty() {
        parts.push(format!("# THE TEXT JUST BEFORE\n{}", before.trim()));
    }
    parts.push(format!("# THE DRAFT\n{}", draft.trim()));
    parts.push(format!("# THE AUTHOR'S NOTES\n{}", notes.trim()));
    parts.push(
        "# TASK\nThe author likes this draft but the notes point out mistakes. List the smallest changes that fix them. \
Each change quotes text exactly as it appears in the draft (\"find\") and gives what replaces it (\"replace\"; empty to cut it). \
Where you cut someone out, cut or mend what depended on them too, so it still reads well. Change nothing the notes are not about."
            .into(),
    );
    vec![Message::system("You are a careful copy editor for a novelist."), Message::user(parts.join("\n\n"))]
}

/// Marks where a change was made, until its capital is seen to.
const SEAM: char = '\u{1}';

/// The draft with the model's changes made, and how many of them could not
/// be found in it. A change is looked for as given, then with its spacing
/// loosened; the seams it leaves (doubled spaces, a stray comma before a
/// full stop, a sentence now starting lower case) are mended, and nothing
/// else is touched.
pub fn apply(draft: &str, changes: &Fixes) -> (String, usize) {
    let mut text = draft.to_string();
    let mut missed = 0;
    for c in &changes.changes {
        let (find, replace) = (c.find.trim(), &c.replace);
        if find.is_empty() {
            continue;
        }
        match locate(&text, find) {
            // A mark at the seam, for its capital once every change is in.
            Some((a, b)) => text.replace_range(a..b, &format!("{}{SEAM}", replace.trim())),
            None => missed += 1,
        }
    }
    while let Some(at) = text.find(SEAM) {
        text.replace_range(at..at + SEAM.len_utf8(), "");
        capital_after(&mut text, at);
    }
    (tidy(&text), missed)
}

/// Where `find` is in `text` as a byte range: exactly, else with any run of
/// whitespace in it matching any run in the text.
fn locate(text: &str, find: &str) -> Option<(usize, usize)> {
    if let Some(a) = text.find(find) {
        return Some((a, a + find.len()));
    }
    let words: Vec<&str> = find.split_whitespace().collect();
    let first = words.first()?;
    let mut from = 0;
    while let Some(i) = text[from..].find(first) {
        let a = from + i;
        let mut at = a;
        let mut ok = true;
        for (n, w) in words.iter().enumerate() {
            if n > 0 {
                let rest = &text[at..];
                let skipped = rest.len() - rest.trim_start().len();
                if skipped == 0 {
                    ok = false;
                    break;
                }
                at += skipped;
            }
            if text[at..].starts_with(w) {
                at += w.len();
            } else {
                ok = false;
                break;
            }
        }
        if ok {
            return Some((a, at));
        }
        from = a + first.len();
    }
    None
}

/// Mend what a cut leaves behind, without touching the paragraphs' breaks.
fn tidy(text: &str) -> String {
    let paragraphs: Vec<String> = text
        .split("\n\n")
        .map(|p| {
            let mut p = p.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
            for (from, to) in [(" ,", ","), (" .", "."), (",.", "."), (", .", "."), ("..", "."), (" ;", ";"), (" !", "!"), (" ?", "?")] {
                while p.contains(from) && !(from == ".." && p.contains("...")) {
                    p = p.replace(from, to);
                }
            }
            p.trim_start_matches([',', ';', '.', ' ']).to_string()
        })
        .collect();
    paragraphs.join("\n\n").trim().to_string()
}

/// After a change at `at`: when what follows now starts a sentence (it
/// comes at the start, or after a full stop), give it its capital.
fn capital_after(text: &mut String, at: usize) {
    let head = text[..at].trim_end_matches([' ', ',', ';']);
    if !(head.is_empty() || head.ends_with(['.', '!', '?', '\n'])) {
        return;
    }
    let Some((i, c)) = text[at..].char_indices().find(|(_, c)| c.is_alphanumeric()) else { return };
    if c.is_lowercase() && text[at..at + i].chars().all(|c| c.is_whitespace() || ",;\"“‘'(".contains(c)) {
        let up: String = c.to_uppercase().collect();
        text.replace_range(at + i..at + i + c.len_utf8(), &up);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixes(v: Value) -> Fixes {
        crate::model::answers::read(&v.to_string()).unwrap()
    }
    use serde_json::{Value, json};

    const DRAFT: &str = "She lit the lamp. Laurie came up the stairs behind her, shaking rain from his coat, and asked if she needed help. She shook her head.\n\nThe storm was hers to keep.";

    #[test]
    fn a_cut_keeps_everything_else_word_for_word() {
        let changes = json!({ "changes": [
            { "find": "Laurie came up the stairs behind her, shaking rain from his coat,", "replace": "" },
            { "find": "and asked if she needed help.", "replace": "" },
        ] });
        let (text, missed) = apply(DRAFT, &fixes(changes));
        assert_eq!(text, "She lit the lamp. She shook her head.\n\nThe storm was hers to keep.");
        assert_eq!(missed, 0);
    }

    #[test]
    fn a_change_is_found_with_its_spacing_loosened_and_a_missing_one_counted() {
        let changes = json!({ "changes": [
            { "find": "She lit  the\nlamp.", "replace": "She lit the oil lamp." },
            { "find": "He was never here.", "replace": "" },
        ] });
        let (text, missed) = apply(DRAFT, &fixes(changes));
        assert!(text.starts_with("She lit the oil lamp. Laurie came"));
        assert_eq!(missed, 1);
    }

    #[test]
    fn a_cut_mid_sentence_leaves_no_stray_marks_and_a_capital() {
        let changes = json!({ "changes": [{ "find": "She lit the lamp. Laurie came up the stairs behind her, shaking rain from his coat, and", "replace": "" }] });
        let (text, _) = apply(DRAFT, &fixes(changes));
        assert!(text.starts_with("Asked if she needed help."), "{text}");
        // Only the seam: the author's own lower case after an ellipsis stays.
        let (kept, _) =
            apply("Wait... no. It was dark.", &fixes(json!({ "changes": [{ "find": "It was dark.", "replace": "It was light." }] })));
        assert_eq!(kept, "Wait... no. It was light.");
        assert_eq!(tidy("It was cold , then .  Dark,."), "It was cold, then. Dark.");
        assert_eq!(tidy("Wait... no."), "Wait... no.");
    }

    #[test]
    fn the_request_carries_the_draft_the_notes_and_what_came_before() {
        let m = messages(
            &Chapter::read(&json!({ "title": "The Last Light", "summary": "Alone." })),
            "Jo climbed.",
            DRAFT,
            "Laurie isn't here yet.",
        );
        let u = m[1].content.as_str();
        assert!(u.contains("# CURRENT CHAPTER: The Last Light\nAlone."));
        assert!(u.contains("# THE TEXT JUST BEFORE\nJo climbed."));
        assert!(u.contains("# THE AUTHOR'S NOTES\nLaurie isn't here yet."));
    }
}
