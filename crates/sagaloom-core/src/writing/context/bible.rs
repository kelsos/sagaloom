//! The story bible as a writing prompt gives it: entries, canon and the voice of each character.

use super::*;

/// ` (also called X, Y)` for an entry with aliases, else nothing.
pub(super) fn aliases(e: &Entry) -> String {
    let a = &e.aliases;
    if a.is_empty() { String::new() } else { format!(" (also called {})", a.join(", ")) }
}

/// ` In this story, unlike canon: X.` for a fan-fiction entry that departs
/// from canon, else nothing.
pub(super) fn unlike_canon(e: &Entry) -> String {
    let d = &e.divergence;
    if d.trim().is_empty() { String::new() } else { format!(" In this story, unlike canon: {}", d.trim()) }
}

/// ` Voice: … Lines they'd say: “…” / “…”.` for a character with a voice
/// set, else nothing.
pub(super) fn voice(c: &Entry) -> String {
    let how = &c.voice;
    let lines: Vec<String> =
        c.lines.iter().map(|l| l.trim().trim_matches(['"', '“', '”'])).filter(|l| !l.is_empty()).map(|l| format!("“{l}”")).collect();
    let mut out = String::new();
    if !how.trim().is_empty() {
        out.push_str(&format!(" Voice: {}", how.trim()));
    }
    if !lines.is_empty() {
        out.push_str(&format!(" Lines they'd say: {}", lines.join(" / ")));
    }
    out
}

/// ` Since “A Merry Christmas”: … In this chapter: …` for an entry's changes over
/// the story (see [`crate::writing::relevance::as_of`]), else nothing.
pub(super) fn changes(e: &Entry) -> String {
    e.changes
        .iter()
        .filter(|c| !c.fact.trim().is_empty())
        .map(|c| {
            let (fact, since) = (&c.fact, &c.since);
            if c.now {
                format!(" In this chapter: {}", fact.trim())
            } else if since.is_empty() {
                format!(" Later in the story: {}", fact.trim())
            } else {
                format!(" Since “{since}”: {}", fact.trim())
            }
        })
        .collect()
}

/// Whether any character in the bible has a voice to keep to.
pub(super) fn voiced(bible: &Bible) -> bool {
    bible.characters.iter().any(|c| !c.voice.trim().is_empty() || !c.lines.is_empty())
}

/// For fan fiction: what it's fan fiction of, and that this book's bible
/// and text win over canon. Models know popular canons well and drift back
/// to them; saying so plainly, with the story's departures, holds them.
pub(crate) fn canon_block(bible: &Bible) -> Option<String> {
    let fandom = &bible.fandom;
    if fandom.trim().is_empty() {
        return None;
    }
    let mut out = format!(
        "This is fan fiction of {}. Use what you know of its canon for anything this book doesn't say. Where the story bible or the text so far differs from canon, they win: never drift back to canon.",
        fandom.trim()
    );
    let divergence = &bible.divergence;
    if !divergence.trim().is_empty() {
        out.push_str(&format!("\nWhere this story departs from canon: {}", divergence.trim()));
    }
    Some(out)
}

/// A lore entry: `name: description`, or just the text when it has no name
/// (older books store lore as plain strings).
pub(super) fn lore_line(l: &Lore) -> String {
    match l {
        Lore::Text(t) => t.clone(),
        Lore::Entry(e) => {
            let line = if e.name.is_empty() { e.description.clone() } else { format!("{}: {}", e.name, e.description) };
            format!("{line}{}{}", changes(e), unlike_canon(e))
        }
    }
}

pub(crate) fn bible_block(bible: &Bible) -> String {
    let mut lines = Vec::new();
    if !bible.characters.is_empty() {
        lines.push("CHARACTERS:".to_string());
        for c in &bible.characters {
            let relations: Vec<String> = c
                .relationships
                .iter()
                .filter(|r| !r.with.trim().is_empty())
                .map(|r| if r.is.is_empty() { r.with.clone() } else { format!("{}: {}", r.with, r.is) })
                .collect();
            lines.push(format!(
                "- {}{}{}: {}{}{}{}{}{}{}",
                c.name,
                if c.role.is_empty() { String::new() } else { format!(" ({})", c.role) },
                aliases(c),
                c.description,
                changes(c),
                if c.arc.is_empty() { String::new() } else { format!(" Arc: {}", c.arc) },
                if c.look.is_empty() { String::new() } else { format!(" Looks like: {}", c.look) },
                if relations.is_empty() { String::new() } else { format!(" Relationships: {}.", relations.join("; ")) },
                unlike_canon(c),
                voice(c),
            ));
        }
    }
    if !bible.locations.is_empty() {
        lines.push("LOCATIONS:".into());
        for l in &bible.locations {
            lines.push(format!("- {}{}: {}{}{}", l.name, aliases(l), l.description, changes(l), unlike_canon(l)));
        }
    }
    let lore: Vec<String> = bible.lore.iter().map(lore_line).filter(|l| !l.trim().is_empty()).collect();
    if !lore.is_empty() {
        lines.push("LORE / RULES:".into());
        lines.extend(lore.into_iter().map(|l| format!("- {l}")));
    }
    let timeline: Vec<String> = bible
        .timeline
        .iter()
        .filter(|e| !e.what.trim().is_empty())
        .map(|e| if e.when.is_empty() { format!("- {}", e.what) } else { format!("- {}: {}", e.when, e.what) })
        .collect();
    if !timeline.is_empty() {
        lines.push("TIMELINE (in story order):".into());
        lines.extend(timeline);
    }
    if !bible.themes.is_empty() {
        lines.push(format!("THEMES: {}", bible.themes.join(", ")));
    }
    lines.join("\n")
}
