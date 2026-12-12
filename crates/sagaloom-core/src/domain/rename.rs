//! Renaming a character, place or rule everywhere: the bible, the outline,
//! the notes and every chapter's prose. A name changes as a whole and in its
//! parts ("Beth March" to "Elizabeth March" also turns a bare "Beth" into
//! "Elizabeth"), whole words only and matching case, so "Beth's" changes and
//! "Bethany" doesn't.
//!
//! Find and replace is the plainer cousin: any text, in the prose only, as
//! typed (not a pattern), optionally matching case and whole words.

use regex::Regex;
use serde_json::Value;

/// Words that come before a name without being it ("Old Laurence").
const TITLES: &[&str] = &[
    "the",
    "old",
    "young",
    "little",
    "mr",
    "mrs",
    "ms",
    "dr",
    "sir",
    "lady",
    "lord",
    "king",
    "queen",
    "captain",
    "aunt",
    "uncle",
    "professor",
];

/// What to replace with what: the whole name, then each part that changed.
/// A part shared with the new name (a family name) is left alone, and so is
/// one too short to be a name on its own.
pub fn pairs(from: &str, to: &str) -> Vec<(String, String)> {
    let (from, to) = (from.trim(), to.trim());
    if from.is_empty() || to.is_empty() || from == to {
        return Vec::new();
    }
    let mut out = vec![(from.to_string(), to.to_string())];
    let words = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    let named = |w: &String| !TITLES.contains(&w.to_lowercase().as_str()) && crate::writing::relevance::names_alone(w);
    let (old, new) = (words(from), words(to));
    if old.len() == new.len() && old.len() > 1 {
        for (o, n) in old.iter().zip(&new) {
            if o != n && named(o) {
                out.push((o.clone(), n.clone()));
            }
        }
    } else if let (Some(o), Some(n)) = (old.iter().find(|w| named(w)), new.iter().find(|w| named(w))) {
        // "Beth March" to "Elizabeth": the first name follows.
        if o != n && old.len() > 1 {
            out.push((o.clone(), n.clone()));
        }
    }
    out
}

/// A matcher for the `pairs`' old names: whole words, longest first, so
/// "Beth March" goes as one before "Beth" could take part of it.
fn matcher(pairs: &[(String, String)]) -> Option<Regex> {
    let mut olds: Vec<&str> = pairs.iter().map(|(o, _)| o.as_str()).collect();
    olds.sort_by_key(|o| std::cmp::Reverse(o.len()));
    if olds.is_empty() {
        return None;
    }
    let alternatives: Vec<String> = olds.iter().map(|o| regex::escape(o)).collect();
    Regex::new(&format!(r"\b(?:{})\b", alternatives.join("|"))).ok()
}

/// Plain find and replace in prose.
pub struct Finder {
    re: Regex,
    with: String,
    /// Not matching case: the replacement follows the case of what it
    /// replaces ("The door" becomes "The gate", "DOOR" becomes "GATE").
    follow_case: bool,
}

impl Finder {
    /// None when there's nothing to find.
    pub fn new(find: &str, with: &str, match_case: bool, whole_words: bool) -> Option<Self> {
        if find.is_empty() {
            return None;
        }
        let mut pattern = regex::escape(find);
        if whole_words {
            // \b only means something next to a word character.
            let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            if word(find.chars().next()) {
                pattern = format!(r"\b{pattern}");
            }
            if word(find.chars().last()) {
                pattern = format!(r"{pattern}\b");
            }
        }
        let re = regex::RegexBuilder::new(&pattern).case_insensitive(!match_case).build().ok()?;
        Some(Finder { re, with: with.to_string(), follow_case: !match_case })
    }

    pub fn count(&self, text: &str) -> usize {
        self.re.find_iter(text).count()
    }

    pub fn apply(&self, text: &str) -> String {
        if !self.follow_case {
            return self.re.replace_all(text, regex::NoExpand(&self.with)).into_owned();
        }
        self.re.replace_all(text, |m: &regex::Captures| cased(&m[0], &self.with)).into_owned()
    }

    /// Up to `n` passages around matches, a few words either side.
    pub fn samples(&self, text: &str, n: usize) -> Vec<String> {
        self.re
            .find_iter(text)
            .take(n)
            .map(|m| {
                let start = text[..m.start()].char_indices().rev().filter(|(_, c)| c.is_whitespace()).nth(5).map_or(0, |(i, _)| i + 1);
                let end = text[m.end()..].char_indices().filter(|(_, c)| c.is_whitespace()).nth(5).map_or(text.len(), |(i, _)| m.end() + i);
                let lead = if start > 0 { "…" } else { "" };
                let tail = if end < text.len() { "…" } else { "" };
                format!("{lead}{}{tail}", text[start..end].trim().replace('\n', " "))
            })
            .collect()
    }
}

/// `with` in the case of `like`: all capitals, a capital first letter, or
/// as typed.
fn cased(like: &str, with: &str) -> String {
    let letters: Vec<char> = like.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() > 1 && letters.iter().all(|c| c.is_uppercase()) {
        return with.to_uppercase();
    }
    let mut w = with.chars();
    match (like.chars().find(|c| c.is_alphabetic()), w.next()) {
        (Some(l), Some(f)) if l.is_uppercase() && like.starts_with(l) => f.to_uppercase().chain(w).collect(),
        _ => with.to_string(),
    }
}

/// Keys whose values are ids, never names.
fn is_id(key: &str) -> bool {
    matches!(key, "id" | "actId" | "chapter")
}

/// A renamer for one rename: counts and replaces in text and JSON.
pub struct Renamer {
    pairs: Vec<(String, String)>,
    re: Option<Regex>,
}

impl Renamer {
    pub fn new(from: &str, to: &str) -> Self {
        let pairs = pairs(from, to);
        let re = matcher(&pairs);
        Renamer { pairs, re }
    }

    /// Whether there's anything to do.
    pub fn is_empty(&self) -> bool {
        self.re.is_none()
    }

    pub fn pairs(&self) -> &[(String, String)] {
        &self.pairs
    }

    /// How many times `text` names it.
    pub fn count(&self, text: &str) -> usize {
        self.re.as_ref().map_or(0, |re| re.find_iter(text).count())
    }

    /// `text` with it renamed.
    pub fn apply(&self, text: &str) -> String {
        let Some(re) = &self.re else { return text.to_string() };
        re.replace_all(text, |m: &regex::Captures| {
            let old = &m[0];
            self.pairs.iter().find(|(o, _)| o == old).map_or(old.to_string(), |(_, n)| n.clone())
        })
        .into_owned()
    }

    /// The first passage of `text` naming it, a few words either side.
    pub fn sample(&self, text: &str) -> Option<String> {
        let m = self.re.as_ref()?.find(text)?;
        let start = text[..m.start()].char_indices().rev().filter(|(_, c)| c.is_whitespace()).nth(5).map_or(0, |(i, _)| i + 1);
        let end = text[m.end()..].char_indices().filter(|(_, c)| c.is_whitespace()).nth(5).map_or(text.len(), |(i, _)| m.end() + i);
        let lead = if start > 0 { "…" } else { "" };
        let tail = if end < text.len() { "…" } else { "" };
        Some(format!("{lead}{}{tail}", text[start..end].trim().replace('\n', " ")))
    }

    /// Mentions in every string inside `v`.
    pub fn count_json(&self, v: &Value) -> usize {
        match v {
            Value::String(s) => self.count(s),
            Value::Array(a) => a.iter().map(|x| self.count_json(x)).sum(),
            Value::Object(o) => o.iter().filter(|(k, _)| !is_id(k)).map(|(_, x)| self.count_json(x)).sum(),
            _ => 0,
        }
    }

    /// `v` with every string in it renamed. Ids and versions are never names,
    /// so they're left as they are.
    pub fn apply_json(&self, v: &Value) -> Value {
        match v {
            Value::String(s) => Value::String(self.apply(s)),
            Value::Array(a) => Value::Array(a.iter().map(|x| self.apply_json(x)).collect()),
            Value::Object(o) => {
                Value::Object(o.iter().map(|(k, x)| (k.clone(), if is_id(k) { x.clone() } else { self.apply_json(x) })).collect())
            }
            other => other.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_name_changes_as_a_whole_and_in_its_changed_parts() {
        assert_eq!(
            pairs("Beth March", "Elizabeth March"),
            [("Beth March".into(), "Elizabeth March".into()), ("Beth".into(), "Elizabeth".into())]
        );
        assert_eq!(
            pairs("Old Laurence", "Old Lawrence"),
            [("Old Laurence".into(), "Old Lawrence".into()), ("Laurence".into(), "Lawrence".into())]
        );
        assert_eq!(pairs("Beth March", "Elizabeth"), [("Beth March".into(), "Elizabeth".into()), ("Beth".into(), "Elizabeth".into())]);
        assert_eq!(pairs("Laurie", "Laurence"), [("Laurie".into(), "Laurence".into())]);
        assert!(pairs("Laurie", "Laurie").is_empty() && pairs("", "x").is_empty());
    }

    #[test]
    fn whole_words_and_matching_case_only() {
        let r = Renamer::new("Beth March", "Elizabeth March");
        let text = "Beth March wrote. Beth's letter reached Jo March. Bethany, beth slept.";
        assert_eq!(r.count(text), 2);
        assert_eq!(r.apply(text), "Elizabeth March wrote. Elizabeth's letter reached Jo March. Bethany, beth slept.");
        assert_eq!(
            r.sample("One two three four five six seven Beth eight nine ten eleven twelve thirteen").unwrap(),
            "…three four five six seven Beth eight nine ten eleven twelve…"
        );
    }

    #[test]
    fn json_is_renamed_except_ids() {
        let r = Renamer::new("Beth", "Elizabeth");
        let v = json!({ "id": "Beth", "name": "Beth", "relationships": [{ "with": "Beth", "is": "Beth's sister" }], "n": 3, "chapter": "Beth" });
        assert_eq!(r.count_json(&v), 3);
        assert_eq!(
            r.apply_json(&v),
            json!({ "id": "Beth", "name": "Elizabeth", "relationships": [{ "with": "Elizabeth", "is": "Elizabeth's sister" }], "n": 3, "chapter": "Beth" })
        );
    }

    #[test]
    fn find_and_replace_as_typed() {
        let f = Finder::new("the club", "The Club", false, true).unwrap();
        let text = "The club knew. Theclub didn't. She left the CLUB at dawn.";
        assert_eq!(f.count(text), 2);
        assert_eq!(f.apply(text), "The Club knew. Theclub didn't. She left The Club at dawn.", "mixed case: as typed");
        let lower = Finder::new("door", "gate", false, true).unwrap();
        assert_eq!(lower.apply("Door. door. DOOR."), "Gate. gate. GATE.");
        let money = Finder::new("$5", "$10 (a fortune)", true, true).unwrap();
        assert_eq!(money.apply("It cost $5. Not $50."), "It cost $10 (a fortune). Not $50.", "typed, not a pattern; no word edge at a $");
        assert_eq!(Finder::new("Ink", "Salt", true, false).unwrap().apply("Ink, inkpot, Inky."), "Salt, inkpot, Salty.");
        assert!(Finder::new("", "x", false, false).is_none());
        assert_eq!(
            f.samples("One two three four five six seven the club eight nine ten eleven twelve thirteen.", 3),
            ["…three four five six seven the club eight nine ten eleven twelve…"]
        );
    }
}
