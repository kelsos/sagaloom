//! Checking a tidied description against the one it replaces.

use super::*;

/// What a tidied description is worth, checked against the one it replaces.
#[derive(Debug, PartialEq)]
pub enum Tidied {
    /// Usable, with the names and numbers it dropped, for the author to see.
    Kept(Vec<String>),
    /// Shorter and in the entry's own words, but too much is missing: these.
    Lost(Vec<String>),
    /// Empty, not shorter, or in words of its own (adding facts).
    Unusable,
}

/// Check a tidied description: it must be shorter, made of the original's
/// words, and keep most of its names and numbers.
pub fn tidied(before: &str, after: &str) -> Tidied {
    let after = after.trim();
    if after.is_empty() || after.len() >= before.trim().len() || !mostly_in(after, before, 0.85) {
        return Tidied::Unusable;
    }
    let (dropped, marked) = lost(before, after);
    // Losing a few is a tidy; losing many is a different entry.
    if dropped.len() * 4 > marked { Tidied::Lost(dropped) } else { Tidied::Kept(dropped) }
}

/// A word, as the name check reads text.
pub(super) static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{Alphabetic}\p{N}]+").unwrap());
/// The first word of a sentence, of a list item after ";", or of a value
/// after ":" ("Wand: Unknown length"): capitalised for where it stands.
pub(super) static LEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?:\A|[.!?;:…]\s+)["“‘'(\[]*([\p{Alphabetic}\p{N}]+)"#).unwrap());
/// An infobox label at the start of a fact, however it's written: "Born: ",
/// "Blood status: ", "Title(s): ".
pub(super) static LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:\A|[.!?;]\s+)(\p{Alphabetic}[\p{Alphabetic}\p{N}()'’ -]{0,40}?):\s").unwrap());

/// The names and numbers in `before` that `after` doesn't have (what a
/// summary must not lose), and how many distinct ones `before` has.
pub(super) fn lost(before: &str, after: &str) -> (Vec<String>, usize) {
    let key = |w: &str| stem(&w.to_lowercase()).to_string();
    let have: HashSet<String> = after.split(|c: char| !c.is_alphanumeric()).map(key).collect();
    // Each capital is judged where it stands: the start of a sentence, a list
    // item or a value isn't a name, and neither is a label a tidy is meant to
    // fold away. A word is still a name wherever else it's capitalised.
    let mut positional: HashSet<usize> = LEAD.captures_iter(before).filter_map(|c| c.get(1)).map(|m| m.start()).collect();
    for label in LABEL.captures_iter(before).filter_map(|c| c.get(1)) {
        positional.extend(WORD.find_iter(label.as_str()).map(|w| label.start() + w.start()));
    }
    let mut marked: Vec<&str> = WORD
        .find_iter(before)
        .filter(|m| {
            let w = m.as_str();
            let number = w.chars().any(|c| c.is_ascii_digit());
            let capital = w.chars().next().is_some_and(char::is_uppercase);
            w.chars().count() > 1 && (number || capital && !positional.contains(&m.start()))
        })
        .map(|m| m.as_str())
        .collect();
    let mut dropped: Vec<String> = Vec::new();
    for w in &marked {
        if !have.contains(&key(w)) && !dropped.iter().any(|d| d == w) {
            dropped.push((*w).to_string());
        }
    }
    marked.sort_unstable();
    marked.dedup();
    (dropped, marked.len())
}
