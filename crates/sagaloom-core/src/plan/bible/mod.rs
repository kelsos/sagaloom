//! Turning the model's reading of a chapter into something the author can
//! act on: bible changes worth showing (matched to the entries they change)
//! and continuity issues anchored to the exact words in the text.

use crate::domain::{Bible, Entry};
use crate::model::answers::{BibleUpdates, Continuity, WikiFacts, WikiRelations};
use serde_json::{Value, json};

use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

use crate::json::s;
use crate::{io::wiki, writing::relevance};

mod anchors;
mod tidy;
mod wiki_page;

pub use anchors::*;
pub use tidy::*;
pub use wiki_page::*;

/// Most proposals shown at once, so a rambling model can't bury the author.
const MOST: usize = 24;

fn key(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The entry in `list` this name refers to: by name or alias, or by first
/// name ("Jo" for "Jo Bhaer"), as the text would refer to them.
pub(crate) fn named_in<'a>(list: impl IntoIterator<Item = &'a Entry>, name: &str) -> Option<&'a Entry> {
    let k = key(name);
    list.into_iter().find(|e| relevance::terms(e).iter().any(|t| key(t) == k))
}

/// The bible's entries of a kind: "character", "location", or "lore" (or
/// "rule", as the model calls it). Lore that's only a line of text has no
/// entry to change.
pub(crate) fn of_kind<'a>(bible: &'a Bible, kind: &str) -> Vec<&'a Entry> {
    match kind {
        "location" => bible.locations.iter().collect(),
        "lore" | "rule" => bible.lore.iter().filter_map(|l| l.entry()).collect(),
        _ => bible.characters.iter().collect(),
    }
}

/// What an entry says already, its names included ("Jo is a writer").
fn known_of(e: &Entry) -> String {
    [e.name.as_str(), &e.aliases.join(" "), &e.description, &e.arc, &e.look].join(" ")
}

/// The names an entry goes by, as one string.
fn names_of(e: &Entry) -> String {
    format!("{} {}", e.name, e.aliases.join(" "))
}

/// Whether `fact` mostly repeats `known`: most of its longer words are
/// already there. Models restate the bible as "new" facts, in other words.
fn repeats(fact: &str, known: &str) -> bool {
    mostly_in(fact, known, 0.6)
}

/// `fact` without the words of `names` (who it's about). Every fact about
/// Jo March says "Jo March"; that neither shows it's on the page nor
/// makes two facts the same.
fn without_names(fact: &str, names: &str) -> String {
    let names: HashSet<String> = words(names).iter().map(|w| stem(w).to_string()).collect();
    fact.split(|c: char| !c.is_alphanumeric())
        .filter(|w| {
            let w = w.to_lowercase();
            !names.contains(stem(&w))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether `fact` (about `names`) is backed by `source`: most of what it
/// says besides their names is in its words.
fn backed(fact: &str, source: &str, names: &str) -> bool {
    mostly_in(&without_names(fact, names), source, 0.6)
}

/// Whether `fact` adds to what's `known` and to the `facts` already taken,
/// leaving out who it's about.
fn adds(fact: &str, known: &str, facts: &[(String, String)], names: &str) -> bool {
    let rest = without_names(fact, names);
    !words(&rest).is_empty() && !repeats(&rest, known) && !facts.iter().any(|(x, _)| repeats(&rest, x))
}

/// The words of `s` that carry meaning: four letters or more, lower case,
/// split at anything that isn't a letter or digit ("Hummel’s" is
/// "halvard").
fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 4).map(String::from).collect()
}

/// A word without its commonest endings, so "remembers" matches
/// "remembered": a retelling changes tense and number.
pub(crate) fn stem(w: &str) -> &str {
    for end in ["ing", "ed", "es", "s"] {
        if let Some(root) = w.strip_suffix(end)
            && root.chars().count() >= 4
        {
            return root;
        }
    }
    w
}

/// Whether at least `ratio` of `s`'s words are words of `source`.
fn mostly_in(s: &str, source: &str, ratio: f64) -> bool {
    let have: HashSet<String> = words(source).iter().map(|w| stem(w).to_string()).collect();
    let want = words(s);
    !want.is_empty() && want.iter().filter(|w| have.contains(stem(w))).count() as f64 >= want.len() as f64 * ratio
}

/// The text's sentences, in order: what a chapter is numbered by when it's
/// read for the bible, so each fact points at the sentence it came from. A
/// closing quote mark stays with its sentence; a line break ends one too.
pub fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if i < start || !matches!(c, '.' | '!' | '?' | '\n') {
            continue;
        }
        let end = i + c.len_utf8();
        let end = end + text[end..].chars().take_while(|c| matches!(c, '"' | '”' | '’' | '\'')).map(char::len_utf8).sum::<usize>();
        out.push(text[start..end].trim());
        start = end;
    }
    out.push(text[start..].trim());
    out.retain(|s| !s.is_empty() && s.chars().any(char::is_alphanumeric));
    out
}

/// Fewer sentences than this are read in one go.
const ONE_PART: usize = 12;

/// Sentences cut into the parts a model reads at the same time: one for a
/// short text, else two of about equal length. A local model writes a fact
/// for nearly every sentence, so the time goes on writing, and two requests
/// served at once (OLLAMA_NUM_PARALLEL) write together nearly twice as fast.
/// Each part comes with the number of its first sentence.
pub fn parts<'a>(sentences: &'a [&'a str]) -> Vec<(usize, &'a [&'a str])> {
    if sentences.len() < ONE_PART {
        return vec![(1, sentences)];
    }
    let total: usize = sentences.iter().map(|s| s.len()).sum();
    let mut seen = 0;
    let half = sentences
        .iter()
        .position(|s| {
            seen += s.len();
            seen * 2 >= total
        })
        .map_or(sentences.len() / 2, |i| i + 1)
        .clamp(1, sentences.len() - 1);
    let (a, b) = sentences.split_at(half);
    vec![(1, a), (half + 1, b)]
}

/// What the model read from each part, as one answer: every part's
/// sentences, and the first voice any of them heard.
pub fn joined(answers: Vec<WikiFacts>) -> WikiFacts {
    let voice = answers.iter().map(|a| a.voice.clone()).find(|v| !v.trim().is_empty()).unwrap_or_default();
    WikiFacts { sentences: answers.into_iter().flat_map(|a| a.sentences).collect(), voice }
}

/// The sentence a fact came from: the one sharing most of its words. Small
/// models often number sentences one off, so the number the model gave
/// only breaks ties.
fn source_of<'a>(sentences: &[&'a str], fact: &str, said: Option<u64>) -> Option<&'a str> {
    let want: Vec<String> = words(fact).iter().map(|w| stem(w).to_string()).collect();
    let said = said.map_or(usize::MAX, |n| (n as usize).saturating_sub(1));
    sentences
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let have: HashSet<String> = words(s).iter().map(|w| stem(w).to_string()).collect();
            (want.iter().filter(|w| have.contains(*w)).count(), i)
        })
        .filter(|(shared, _)| *shared > 0)
        .max_by_key(|&(shared, i)| (shared, std::cmp::Reverse(i.abs_diff(said))))
        .map(|(_, i)| sentences[i])
}

/// A name for something new worth an entry: it has a proper noun in it
/// ("Annie", "Orchard House"), not just "the lamp" or "chart table".
fn proper(name: &str) -> bool {
    name.split_whitespace()
        .filter(|w| !matches!(key(w).as_str(), "the" | "a" | "an"))
        .any(|w| w.chars().next().is_some_and(char::is_uppercase))
}

/// New facts gathered for one entry.
struct Grouped<'a> {
    kind: &'static str,
    /// The bible's entry, if it's there.
    existing: Option<&'a Entry>,
    name: String,
    /// Each fact, and the sentence of the text it came from.
    facts: Vec<(String, String)>,
    /// For each fact, whether the chapter makes it true (a change from
    /// then on) rather than telling what was always so.
    changes: Vec<bool>,
}

/// Words that say a thing has long been so, which small models still take
/// for a change: "she has always been afraid of deep water".
const LONG_SO: &[&str] = &["always", "used to", "ever since", "years ago", "as a child", "since childhood", "all her life", "all his life"];

/// Words that say something happens and stays so: a loss, a wound, a death,
/// a secret learned. ("Left" and "took" are left out: "her left hand", "it
/// took an hour".)
const HAPPENS: &[&str] = &[
    "lost",
    "loses",
    "gone",
    "broke",
    "broken",
    "breaks",
    "burned",
    "burnt",
    "bandaged",
    "wounded",
    "injured",
    "died",
    "dies",
    "dead",
    "killed",
    "stolen",
    "stole",
    "destroyed",
    "learned",
    "learns",
    "discovered",
    "found out",
    "married",
    "betrayed",
    "fled",
    "vanished",
];

/// A sentence's words, lower case, spaced so whole words and phrases match.
fn spaced(sentence: &str) -> String {
    let lower = sentence.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    format!(" {} ", words.join(" "))
}

/// Whether a sentence says what it tells has long been so.
fn long_so(sentence: &str) -> bool {
    let s = spaced(sentence);
    LONG_SO.iter().any(|w| s.contains(&format!(" {w} ")))
}

/// Whether a sentence says something happens that stays so.
fn happens(sentence: &str) -> bool {
    let s = spaced(sentence);
    HAPPENS.iter().any(|w| s.contains(&format!(" {w} ")))
}

/// Most new facts added to one entry at once.
const FACTS_EACH: usize = 4;

/// The model's new facts, read sentence by sentence from `text` (the
/// numbering is [`sentences`]'s) and each in the chapter's own words (the
/// rest are inventions and dropped), grouped into the entries they're about,
/// each with the sentence it came from: the author ticks the ones to add to
/// an entry's description (nothing already there is touched). Something new
/// with a proper name becomes a new entry. Facts that restate what the
/// entry says already are dropped, and so are entries left with none.
/// Events become timeline entries tied to `chapter`, unless the timeline has
/// them already.
pub fn proposals(bible: &Bible, d: &BibleUpdates, text: &str, chapter: &str) -> Vec<Value> {
    const KINDS: [&str; 3] = ["character", "location", "rule"];
    // In the order first met.
    let mut entries: Vec<Grouped> = Vec::new();
    let numbered = sentences(text);
    let said = d.sentences.iter().flat_map(|n| n.facts.iter().map(move |f| (n, f)));
    for (n, f) in said {
        let (mut about, fact) = (f.about.trim().to_string(), f.fact.trim().to_string());
        let Some(source) = source_of(&numbered, &fact, n.n) else { continue };
        // The fact must be in the chapter's words (with names for he and
        // she): one with words of its own is the model reading in.
        if about.is_empty() || fact.is_empty() || !backed(&fact, text, &about) {
            continue;
        }
        // "Laurie's brother" (or "Laurie' brother") is something to know about Laurie.
        let owner = ["'s ", "’s ", "' ", "’ "].iter().find_map(|p| about.split_once(p)).map(|(o, _)| o.trim().to_string());
        if let Some(owner) = owner
            && (KINDS.iter().any(|kind| named_in(of_kind(bible, kind), &owner).is_some()) || proper(&owner))
        {
            about = owner;
        }
        // Look in every list: a model may call a person a location.
        let found = KINDS.iter().find_map(|kind| named_in(of_kind(bible, kind), &about).map(|e| (*kind, e)));
        let (kind, existing) = match found {
            Some((kind, e)) => (kind, Some(e)),
            None => (KINDS.into_iter().find(|k| *k == f.kind).unwrap_or("character"), None),
        };
        if existing.is_none() && kind != "rule" && !proper(&about) {
            continue;
        }
        // What the entry says already, its names included ("Jo is a writer").
        let known = existing
            .map(|e| format!("{} {}", known_of(e), e.changes.iter().map(|c| c.fact.as_str()).collect::<Vec<_>>().join(" ")))
            .unwrap_or_default();
        let at =
            entries.iter().position(|g| g.kind == kind && (g.existing.is_some() && g.existing == existing || key(&g.name) == key(&about)));
        let at = at.unwrap_or_else(|| {
            let name = existing.map_or(about.clone(), |e| e.name.clone());
            entries.push(Grouped { kind, existing, name, facts: Vec::new(), changes: Vec::new() });
            entries.len() - 1
        });
        let Grouped { facts, changes, .. } = &mut entries[at];
        let mut fact = fact;
        if !fact.ends_with(['.', '!', '?']) {
            fact.push('.');
        }
        let names = existing.map_or(about.clone(), names_of);
        if facts.len() < FACTS_EACH && adds(&fact, &known, facts, &names) {
            facts.push((fact, source.to_string()));
            // Only something already in the bible can change; a new entry
            // starts from what the chapter says.
            // Small models mark this unreliably: a sentence saying something
            // happened counts too, one saying it was long so never does.
            changes.push(existing.is_some() && (f.change || happens(source)) && !long_so(source));
        }
    }
    let mut out = Vec::new();
    for Grouped { kind, existing, name, facts, changes } in entries {
        if facts.is_empty() {
            continue;
        }
        out.push(json!({
            "kind": if kind == "rule" { "lore" } else { kind },
            "name": name,
            "existing": existing.is_some(),
            "before": existing.map(|e| e.description.clone()).unwrap_or_default(),
            "facts": facts
                .into_iter()
                .zip(changes)
                .map(|((fact, source), change)| json!({ "fact": fact, "source": source, "change": change }))
                .collect::<Vec<_>>(),
            "chapter": chapter,
        }));
    }
    let timeline: Vec<String> = bible.timeline.iter().map(|e| key(&e.what)).collect();
    for e in &d.events {
        let what = e.what.trim();
        if what.is_empty() || timeline.contains(&key(what)) {
            continue;
        }
        out.push(json!({ "kind": "event", "when": e.when.trim(), "what": what, "chapter": chapter }));
    }
    out.truncate(MOST);
    out
}

#[cfg(test)]
mod tests;
