//! Finding what a model quoted in the text, and keeping only the
//! continuity issues it can point to.

use super::*;

/// A typographer's quote mark or dash as the plain one a model types.
pub(super) fn plain(c: char) -> char {
    match c {
        '’' | '‘' | '′' => '\'',
        '“' | '”' | '″' => '"',
        '–' | '—' => '-',
        c => c,
    }
}

/// Where `quote` is in `text`, as UTF-16 offsets (what the editor uses).
/// Exact first; failing that, ignoring case, runs of whitespace, and curly
/// versus straight quote marks, since models re-space, re-case and
/// re-punctuate what they copy.
pub fn locate(text: &str, quote: &str) -> Option<(usize, usize)> {
    let quote = quote.trim().trim_matches(|c| matches!(c, '"' | '“' | '”' | '\'' | '‘' | '’')).trim();
    if quote.is_empty() {
        return None;
    }
    let utf16 = |b: usize| text[..b].encode_utf16().count();
    if let Some(i) = text.find(quote) {
        return Some((utf16(i), utf16(i + quote.len())));
    }
    // Fold both sides to lower-case words, remembering where each folded
    // character came from in the text.
    let mut folded = String::new();
    let mut origin = Vec::new();
    let mut gap = false;
    for (i, c) in text.char_indices() {
        if c.is_whitespace() {
            gap = !folded.is_empty();
            continue;
        }
        if gap {
            folded.push(' ');
            origin.push(i);
            gap = false;
        }
        for l in c.to_lowercase() {
            folded.push(plain(l));
            origin.push(i);
        }
        // Keep `origin` indexed by byte of `folded`.
        while origin.len() < folded.len() {
            origin.push(i);
        }
    }
    let q: String = key(quote).chars().map(plain).collect();
    let at = folded.find(&q)?;
    let start = origin[at];
    let last = origin[at + q.len() - 1];
    let end = last + text[last..].chars().next().map_or(0, char::len_utf8);
    Some((utf16(start), utf16(end)))
}

/// "The story bible states that X" as "X". The framing makes a model more
/// willing to call anything a contradiction.
pub fn bare(fact: &str) -> String {
    let mut f = fact.trim();
    // "…, as stated in the Story Bible": where it came from, not the fact.
    let lower = f.to_lowercase();
    let cut = [", as stated in", " as stated in", ", according to", " according to", " (from the", " (story bible"]
        .iter()
        .filter_map(|tail| lower.rfind(tail))
        .filter(|at| lower[*at..].contains("bible") || lower[*at..].contains("story so far"))
        .min();
    let owned;
    if let Some(at) = cut {
        owned = format!("{}.", f[..at].trim_end());
        f = &owned;
    }
    let lower = f.to_lowercase();
    for lead in ["the story bible", "the bible", "the story so far"] {
        if let Some(rest) = lower.strip_prefix(lead) {
            for verb in [" states that ", " says that ", " establishes that ", " notes that "] {
                if rest.starts_with(verb) {
                    let cut = lead.len() + verb.len();
                    let rest = &f[cut..];
                    let mut c = rest.chars();
                    return c.next().map(|x| x.to_uppercase().chain(c).collect()).unwrap_or_default();
                }
            }
        }
    }
    f.to_string()
}

/// Whether a fact a model says was contradicted is really in `source` (the
/// bible and story so far it was shown). Models paraphrase what they copy,
/// so it's enough that most of its longer words are there; an absence ("the
/// bible doesn't mention a storm") never counts, since new detail is how a
/// story moves on.
pub fn grounded(fact: &str, source: &str) -> bool {
    let lower = fact.to_lowercase();
    let absence = ["not mention", "no mention", "doesn't mention", "not describe", "not say", "not state", "not establish"];
    if absence.iter().any(|a| lower.contains(a)) {
        return false;
    }
    let source = source.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| w.chars().count() >= 4).collect();
    !words.is_empty() && words.iter().filter(|w| source.contains(**w)).count() * 5 >= words.len() * 3
}

/// The model's continuity issues worth a second look: each points at real
/// words in `text` (with where they are, and the words themselves, since the
/// author may type before looking) and at a fact really in `source`. Ones it
/// can't place, or that only say something is new, are dropped.
pub fn candidates(text: &str, source: &str, d: &Continuity) -> Vec<Value> {
    split_candidates(text, source, d).0
}

/// [`candidates`], and beside them the issues that point at real words but
/// name no fact in `source`: what a model leaves when a sentence breaks a
/// rule of the telling (whose point of view) rather than a fact. Each has
/// its place, its words and its problem.
pub fn split_candidates(text: &str, source: &str, d: &Continuity) -> (Vec<Value>, Vec<Value>) {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (mut out, mut loose): (Vec<Value>, Vec<Value>) = (Vec::new(), Vec::new());
    for i in &d.issues {
        let problem = i.problem.trim().to_string();
        let fact = bare(&i.contradicts);
        let Some((start, end)) = locate(text, &i.quote) else { continue };
        if out.iter().any(|o| o["start"] == start) {
            continue;
        }
        let quote = String::from_utf16_lossy(&units[start..end]);
        let issue = json!({ "start": start, "end": end, "quote": quote, "problem": problem, "fact": fact });
        if !problem.is_empty() && grounded(&fact, source) {
            // A fact for words already set aside without one: the fact wins.
            loose.retain(|o| o["start"] != start);
            out.push(issue);
        } else if !loose.iter().any(|o| o["start"] == start) {
            loose.push(issue);
        }
    }
    out.truncate(8);
    loose.truncate(8);
    (out, loose)
}
