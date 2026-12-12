//! A character or a place drafted in conversation: the author describes
//! them roughly, the model drafts them whole, the author asks for changes,
//! and the latest draft becomes a bible entry. The chat model may be a small
//! character generator with a 4K window, so what it's sent is kept brief:
//! the book in a few lines, the cast (and places) by name, the opening
//! request and the last few turns.

use crate::domain::Meta;
use crate::model::message::{Message, Messages, Role};
use serde_json::{Value, json};

use crate::domain::{Bible, Entry};
use crate::json::{clip, s};
use crate::model::answers::{CharacterFields, PlaceFields};
use crate::plan::bible::named_in;

/// How much of the conversation is sent, in characters (about 1.5K tokens):
/// the opening request always, then the latest turns that fit.
const HISTORY: usize = 6000;
/// The cast listed for the model, at most.
const CAST: usize = 24;
/// What the manuscript shows of a character being reworked, in characters
/// (about 600 tokens), and at most this many sentences from one chapter.
const EXCERPTS: usize = 2400;
const PER_CHAPTER: usize = 3;

/// Whether `sentence` names `term` as a whole word (both lower case).
fn names(sentence: &str, term: &str) -> bool {
    sentence.match_indices(term).any(|(i, _)| {
        let before = sentence[..i].chars().next_back();
        let after = sentence[i + term.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// The sentences that name a character, a few from each chapter in story
/// order, under the chapter's title, as much as fits.
pub fn excerpts(entry: &Entry, chapters: &[Value]) -> String {
    let terms: Vec<String> = crate::writing::relevance::terms(entry).into_iter().filter(|t| !t.is_empty()).collect();
    if terms.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for c in chapters {
        let text = s(c, "content");
        let found: Vec<&str> = crate::plan::bible::sentences(&text)
            .into_iter()
            .map(str::trim)
            .filter(|x| {
                let lower = x.to_lowercase();
                terms.iter().any(|t| names(&lower, t))
            })
            .take(PER_CHAPTER)
            .collect();
        if found.is_empty() {
            continue;
        }
        let block = format!("[{}] {}\n", or_untitled(&s(c, "title")), found.join(" "));
        if out.len() + block.len() > EXCERPTS {
            break;
        }
        out.push_str(&block);
    }
    out.trim_end().to_string()
}

/// What a chat drafts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Character,
    Location,
}

impl Kind {
    pub fn parse(s: &str) -> Self {
        if s == "location" { Kind::Location } else { Kind::Character }
    }

    /// Its list in the bible.
    /// The bible's entries of this kind.
    pub fn of(self, bible: &Bible) -> &[Entry] {
        match self {
            Kind::Character => &bible.characters,
            Kind::Location => &bible.locations,
        }
    }

    fn noun(self) -> &'static str {
        match self {
            Kind::Character => "character",
            Kind::Location => "place",
        }
    }

    /// Said after each of the author's later turns: models asked for a
    /// change otherwise answer with the change alone.
    fn whole(self) -> String {
        format!("(Reply with the whole {} as it stands now, under every heading.)", self.noun())
    }
}

/// The headings every character draft uses, in order; the fields step reads them.
pub const HEADINGS: [&str; 8] = ["Name", "Role", "Description", "Look", "Voice", "Lines", "Arc", "Relationships"];

/// What a character draft says under each heading.
const CHARACTER_FORMAT: &str = "Name: their name (not one of the cast's)\n\
Role: their part in the story, in a few words\n\
Description: who they are, where they come from, what they want and what they fear, in four to six sentences\n\
Look: how they look and carry themselves\n\
Voice: how they talk: register, habits, words they'd use or never would\n\
Lines: two or three things they'd say, each on its own line in quotes, nothing else\n\
Arc: how they change over the book, in a sentence or two\n\
Relationships: one per line, Name: what they are to each other (people in the cast, or new ones by name)";

/// What a place draft says under each heading.
const PLACE_FORMAT: &str = "Name: its name (not one of the places above)\n\
Kind: what sort of place it is, in a few words\n\
Description: what it is, its history, and what it means in the story, in four to six sentences\n\
Senses: what you see, hear, smell and feel there\n\
Details: three or four things in the place itself (objects, marks, features), each on its own line; things, not writing advice\n\
People: one per line, Name: what the place is to them (people in the cast, or new ones by name)";

/// A bible list as "- Name: their role" (or the start of their
/// description), at most `CAST` of them, leaving out `about`.
pub(crate) fn listed(list: &[Entry], about: &str) -> Vec<String> {
    list.iter()
        .filter(|c| !c.name.trim().is_empty() && !c.name.trim().eq_ignore_ascii_case(about.trim()))
        .take(CAST)
        .map(|c| {
            let note = clip(if c.role.trim().is_empty() { &c.description } else { &c.role }, 80);
            if note.trim().is_empty() { format!("- {}", c.name.trim()) } else { format!("- {}: {}", c.name.trim(), note.trim()) }
        })
        .collect()
}

/// The book, its cast and (for a place) its places, in a few lines.
fn book_brief(meta: &Meta, bible: &Bible, about: &str, kind: Kind) -> String {
    let mut out = format!("BOOK: {}", or_untitled(&meta.title));
    for (label, key) in [("Genre", "genre"), ("Premise", "premise"), ("Point of view", "pov")] {
        let v = match key {
            "genre" => &meta.genre,
            "premise" => &meta.premise,
            _ => &meta.pov,
        };
        if !v.trim().is_empty() {
            out.push_str(&format!("\n{label}: {}", clip(v.trim(), 500)));
        }
    }
    let not = if kind == Kind::Character { about } else { "" };
    let cast = listed(&bible.characters, not);
    if !cast.is_empty() {
        let head = if kind == Kind::Character { "THE CAST SO FAR (don't reuse these names)" } else { "THE CAST" };
        out.push_str(&format!("\n{head}:\n{}", cast.join("\n")));
    }
    if kind == Kind::Location {
        let places = listed(&bible.locations, about);
        if !places.is_empty() {
            out.push_str(&format!("\nTHE PLACES SO FAR (don't reuse these names):\n{}", places.join("\n")));
        }
    }
    out
}

fn or_untitled(t: &str) -> &str {
    if t.trim().is_empty() { "Untitled" } else { t.trim() }
}

/// An existing entry as a draft in the headed format, to rework.
pub fn entry_as_draft(e: &Entry, kind: Kind) -> String {
    if kind == Kind::Location {
        return [("Name", &e.name), ("Description", &e.description)]
            .iter()
            .filter(|(_, v)| !v.trim().is_empty())
            .map(|(h, v)| format!("{h}: {}", v.trim()))
            .collect::<Vec<_>>()
            .join("\n");
    }
    let lines = e.lines.iter().map(|l| format!("\"{}\"", l.trim().trim_matches('"'))).collect::<Vec<_>>().join("\n");
    let rels = e
        .relationships
        .iter()
        .filter(|r| !r.with.trim().is_empty())
        .map(|r| format!("{}: {}", r.with.trim(), r.is.trim()))
        .collect::<Vec<_>>()
        .join("\n");
    let field = |v: &String| v.trim().to_string();
    let values = [field(&e.name), field(&e.role), field(&e.description), field(&e.look), field(&e.voice), lines, field(&e.arc), rels];
    HEADINGS.iter().zip(values).filter(|(_, v)| !v.is_empty()).map(|(h, v)| format!("{h}: {v}")).collect::<Vec<_>>().join("\n")
}

/// The conversation as sent: the opening request, then as many of the
/// latest turns as fit, oldest first.
fn trimmed(history: &[Value]) -> Messages {
    trimmed_to(history, HISTORY)
}

/// [`trimmed`] within `budget` characters.
pub(crate) fn trimmed_to(history: &[Value], budget: usize) -> Messages {
    let turns: Messages = Message::list(history).into_iter().filter(|m| m.role != Role::System && !m.content.trim().is_empty()).collect();
    let Some((first, rest)) = turns.split_first() else { return vec![] };
    let mut room = budget.saturating_sub(first.content.len());
    let mut kept: Messages = Vec::new();
    for m in rest.iter().rev() {
        let n = m.content.len();
        if n > room {
            break;
        }
        room -= n;
        kept.push(m.clone());
    }
    kept.reverse();
    // The turn after the opening request should be the model's: drop a
    // leading user turn the trim left stranded.
    if kept.first().is_some_and(|m| m.role == Role::User) && turns.len() > kept.len() + 1 {
        kept.remove(0);
    }
    std::iter::once(Message::user(first.content.clone())).chain(kept).collect()
}

/// The chat. There's no system prompt of ours: a character generator is
/// trained under its own (its Modelfile's), and drafts in the asked format
/// only while that one stands. So the book, the cast and the format lead the
/// first message, then the request; an entry being reworked goes first as
/// the model's own draft.
pub fn chat_messages(kind: Kind, meta: &Meta, bible: &Bible, about: Option<&Entry>, shown: &str, history: &[Value]) -> Messages {
    let name = about.map(|e| e.name.clone()).unwrap_or_default();
    let (noun, them, format) = match kind {
        Kind::Character => ("character", "them", CHARACTER_FORMAT),
        Kind::Location => ("place", "it", PLACE_FORMAT),
    };
    let intro = format!(
        "Create a {noun} for my novel. Draft {them} whole, then rework the draft as I ask.\n\n\
{}\n\n\
Every reply is the whole {noun} as it stands now, with these headings at the start of their lines:\n\
{format}\n\n\
Then, after a blank line, at most one short question about what to decide next.\n\
Keep to what I ask. Between drafts, change only what I ask to change. Keep the cast{} as described above. Fit the book's genre, period and tone. Plain English, no markdown.",
        book_brief(meta, bible, &name, kind),
        if kind == Kind::Location { " and places" } else { "" }
    );
    let whole = kind.whole();
    let mut turns = trimmed(history);
    for (i, t) in turns.iter_mut().enumerate() {
        if i > 0 && t.role == Role::User {
            *t = Message::user(format!("{}\n\n{whole}", t.content.trim()));
        }
    }
    if let Some(e) = about {
        // The entry stands as the model's first draft; the author's turns
        // follow. What the chapters show of them is what a rework keeps to.
        let who = e.name.trim().to_string();
        let shown = if shown.trim().is_empty() {
            String::new()
        } else {
            format!("\n\nWHAT THE MANUSCRIPT SHOWS OF {} (keep to this):\n{}", who.to_uppercase(), shown.trim())
        };
        let mut out = vec![
            Message::user(format!("{intro}{shown}\n\nRework {who} from the story bible.")),
            Message::assistant(entry_as_draft(e, kind)),
        ];
        // Here the first turn is already a change to a draft.
        if let Some(first) = turns.first_mut() {
            *first = Message::user(format!("{}\n\n{whole}", first.content.trim()));
        }
        out.extend(turns);
        return out;
    }
    if let Some(first) = turns.first_mut() {
        *first = Message::user(format!("{intro}\n\nThe {noun}: {}", first.content.trim()));
    }
    turns
}

/// Read the drafts into bible fields (the helper model, with a schema).
/// The last is the current one; earlier ones fill what it leaves out, as a
/// reply that lists only its changes does.
pub fn fields_messages(kind: Kind, drafts: &[String], cast: &[String]) -> Messages {
    let cast = if cast.is_empty() { "(none yet)".to_string() } else { cast.join(", ") };
    let recent: Vec<&String> = drafts.iter().filter(|d| !d.trim().is_empty()).rev().take(3).collect();
    let shown = recent
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| {
            format!("DRAFT {}{}:\n\"\"\"{}\"\"\"", i + 1, if i + 1 == recent.len() { " (the latest)" } else { "" }, clip(d.trim(), 4000))
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    if kind == Kind::Location {
        let user = format!(
            r#"A place drafted for a novel, draft by draft:
{shown}

The latest draft is the place now. Where it gives only changes or additions, the rest stays as the earlier drafts have it.

The book's characters: {cast}

Fill the story-bible entry for this place, in the drafts' own words:
- name: its name. kind: what sort of place it is, a few words.
- description: what it is, its history, what it means in the story.
- senses: what you see, hear, smell and feel there, or "".
- details: the particular things in it (objects, marks, features), one each; leave out advice about what to write.
- people: each person it matters to: "with" is their name as written, "is" what the place is to them.
Add nothing the drafts don't say.

Return JSON: {{"name":"","kind":"","description":"","senses":"","details":[""],"people":[{{"with":"","is":""}}]}}"#,
        );
        return vec![
            Message::system("You fill in a novel's story bible from a draft. Be exact. Respond with JSON only."),
            Message::user(&user),
        ];
    }
    let user = format!(
        r#"A character drafted for a novel, draft by draft:
{shown}

The latest draft is the character now. Where it gives only changes or additions, the rest stays as the earlier drafts have it.

The book's other characters: {cast}

Fill the story-bible entry for this character, in the drafts' own words:
- name: their full name. role: their part in the story, a few words.
- description: who they are, history, wants and fears.
- look, voice, arc: as the drafts say, or "" if they don't.
- lines: things they say, without quote marks.
- relationships: each person they're related to: "with" is that person's name as written, "is" what they are to each other.
Add nothing the drafts don't say.

Return JSON: {{"name":"","role":"","description":"","look":"","voice":"","lines":[""],"arc":"","relationships":[{{"with":"","is":""}}]}}"#,
    );
    vec![Message::system("You fill in a novel's story bible from a draft. Be exact. Respond with JSON only."), Message::user(&user)]
}

/// A place's fields folded into the one description the bible keeps for a
/// place (it's what the writer is shown): its kind, then the description,
/// then its senses, details and the people it matters to.
pub fn place_from_fields(d: &PlaceFields, bible: &Bible) -> Value {
    let name = d.name.trim().split(',').next().unwrap_or_default().trim().to_string();
    let kind = d.kind.trim().trim_end_matches('.').to_string();
    let desc = d.description.trim().to_string();
    let mut parts: Vec<String> = Vec::new();
    let opening = if kind.is_empty() || desc.to_lowercase().contains(&kind.to_lowercase()) {
        desc
    } else {
        let mut k = kind.clone();
        if let Some(c) = k.get_mut(0..1) {
            c.make_ascii_uppercase();
        }
        format!("{k}. {desc}").trim().to_string()
    };
    parts.push(opening);
    if !d.senses.trim().is_empty() {
        parts.push(format!("Senses: {}", d.senses.trim()));
    }
    let details: Vec<String> =
        d.details.iter().map(|x| x.trim().trim_end_matches('.').to_string()).filter(|x| !x.is_empty()).take(6).collect();
    if !details.is_empty() {
        parts.push(format!("Details: {}.", details.join("; ")));
    }
    let people: Vec<String> = d
        .people
        .iter()
        .filter_map(|p| {
            let who = p.with.trim().to_string();
            let is = p.is.trim().trim_end_matches('.').to_string();
            if who.is_empty() {
                return None;
            }
            let who = named_in(&bible.characters, &who).map_or(who, |e| e.name.clone());
            Some(if is.is_empty() { who } else { format!("{who} ({is})") })
        })
        .collect();
    if !people.is_empty() {
        parts.push(format!("People: {}.", people.join("; ")));
    }
    let description = parts.into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join("\n");
    json!({ "name": name, "description": description })
}

/// The model's fields cleaned for the bible: trimmed, lines without quotes,
/// relationships named as the bible names them, none with the character
/// themself.
pub fn entry_from_fields(d: &CharacterFields, bible: &Bible) -> Value {
    let t = |v: &String| v.trim().to_string();
    // "Minna Bhaer, the postmaster's daughter" is Minna Bhaer.
    let name = d.name.trim().split(',').next().unwrap_or_default().trim().to_string();
    let lines: Vec<String> =
        d.lines.iter().map(|l| l.trim().trim_matches(['"', '“', '”', '\'']).trim().to_string()).filter(|l| !l.is_empty()).take(6).collect();
    let mut relationships: Vec<Value> = Vec::new();
    for r in &d.relationships {
        let who = r.with.trim().to_string();
        let is = r.is.trim().trim_end_matches('.').to_string();
        // "Jo Bhaer, the lighthouse keeper, is her lover" is "the lighthouse keeper, is her lover".
        let is = is.strip_prefix(&format!("{who}, ")).map_or(is.clone(), str::to_string);
        if who.is_empty() || is.is_empty() || who.eq_ignore_ascii_case(&name) {
            continue;
        }
        let with = named_in(&bible.characters, &who).map_or(who, |e| e.name.clone());
        if !relationships.iter().any(|x| s(x, "with").eq_ignore_ascii_case(&with)) {
            relationships.push(json!({ "with": with, "is": is }));
        }
    }
    json!({
        "name": name, "role": t(&d.role), "description": t(&d.description), "look": t(&d.look),
        "voice": t(&d.voice), "lines": lines, "arc": t(&d.arc), "relationships": relationships,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat_messages(kind: Kind, meta: &Value, bible: &Value, about: Option<&Value>, shown: &str, history: &[Value]) -> Messages {
        super::chat_messages(kind, &Meta::read(meta), &Bible::read(bible), about.map(Entry::read).as_ref(), shown, history)
    }

    fn excerpts(entry: &Value, chapters: &[Value]) -> String {
        super::excerpts(&Entry::read(entry), chapters)
    }

    fn bible() -> Value {
        json!({ "characters": [
            { "name": "Jo Bhaer", "role": "the lighthouse keeper", "lines": ["Wind it."], "relationships": [{ "with": "Beth", "is": "sister" }] },
            { "name": "Beth", "description": "Her younger sister, a pianist." },
        ] })
    }

    #[test]
    fn the_chat_knows_the_book_and_the_cast() {
        let meta = json!({ "title": "A Merry Christmas", "genre": "Literary", "premise": "A keeper finds letters from the drowned." });
        let h = [json!({ "role": "user", "content": "A smuggler who owes the club." })];
        let m = chat_messages(Kind::Character, &meta, &bible(), None, "", &h);
        // No system prompt: the model's own stands.
        assert_eq!(m.len(), 1);
        let first = m[0].content.as_str();
        assert!(first.contains("BOOK: A Merry Christmas"));
        assert!(first.contains("- Jo Bhaer: the lighthouse keeper"));
        assert!(first.contains("- Beth: Her younger sister"));
        assert!(first.contains("Relationships: one per line"));
        assert!(first.ends_with("The character: A smuggler who owes the club."));
    }

    #[test]
    fn reworking_an_entry_starts_from_it_and_leaves_it_out_of_the_cast() {
        let b = bible();
        let jo = &b["characters"][0];
        let m = chat_messages(
            Kind::Character,
            &json!({}),
            &b,
            Some(jo),
            "[A Merry Christmas] Jo wound the lamp.",
            &[json!({ "role": "user", "content": "Make her older." })],
        );
        let first = m[0].content.as_str();
        assert!(!first.contains("- Jo Bhaer"));
        assert!(first.ends_with("Rework Jo Bhaer from the story bible."));
        assert!(first.contains("WHAT THE MANUSCRIPT SHOWS OF JO BHAER (keep to this):\n[A Merry Christmas] Jo wound the lamp."));
        assert_eq!(m[2].content, format!("Make her older.\n\n{}", Kind::Character.whole()));
        let draft = m[1].content.as_str();
        assert!(draft.starts_with("Name: Jo Bhaer\nRole: the lighthouse keeper"));
        assert!(draft.contains("Lines: \"Wind it.\""));
        assert!(draft.contains("Relationships: Beth: sister"));
    }

    #[test]
    fn later_turns_ask_for_the_whole_character_and_fields_read_every_draft() {
        let h = [
            json!({ "role": "user", "content": "A smuggler." }),
            json!({ "role": "assistant", "content": "Name: Sallie\nLook: Grey coat." }),
            json!({ "role": "user", "content": "Older." }),
        ];
        let m = chat_messages(Kind::Character, &json!({}), &bible(), None, "", &h);
        assert!(!m[0].content.clone().contains(&Kind::Character.whole()));
        assert_eq!(m[2].content, format!("Older.\n\n{}", Kind::Character.whole()));
        let f = fields_messages(Kind::Character, &["Name: Sallie\nLook: Grey coat.".into(), "Description (addition): fifty.".into()], &[]);
        let asked = f[1].content.clone();
        assert!(asked.contains("DRAFT 1:\n\"\"\"Name: Sallie"));
        assert!(asked.contains("DRAFT 2 (the latest):\n\"\"\"Description (addition)"));
    }

    #[test]
    fn excerpts_are_the_sentences_that_name_them_chapter_by_chapter() {
        let jo = json!({ "name": "Jo Bhaer", "aliases": ["the keeper"] });
        let chapters = [
            json!({ "title": "Playing Pilgrims", "content": "Rain fell. Jo wound the lamp. Joanna was elsewhere. The keeper slept late." }),
            json!({ "title": "", "content": "Nobody came." }),
            json!({ "title": "A Merry Christmas", "content": "Laurie asked for Jo Bhaer by name." }),
        ];
        assert_eq!(
            excerpts(&jo, &chapters),
            "[Playing Pilgrims] Jo wound the lamp. The keeper slept late.\n[A Merry Christmas] Laurie asked for Jo Bhaer by name."
        );
        assert_eq!(excerpts(&json!({ "name": "" }), &chapters), "");
    }

    #[test]
    fn a_place_chat_lists_the_places_and_folds_its_fields_into_a_description() {
        let mut b = bible();
        b["locations"] = json!([{ "name": "The Light", "description": "The lighthouse on the point." }, { "name": "Concord", "role": "" }]);
        let h = [json!({ "role": "user", "content": "A drowned chapel." })];
        let first = chat_messages(Kind::Location, &json!({}), &b, None, "", &h)[0].content.clone();
        assert!(first.starts_with("Create a place for my novel."));
        assert!(first.contains("THE CAST:\n- Jo Bhaer: the lighthouse keeper"));
        assert!(first.contains("THE PLACES SO FAR (don't reuse these names):\n- The Light: The lighthouse on the point.\n- Concord"));
        assert!(first.contains("Senses: what you see"));
        assert!(first.ends_with("The place: A drowned chapel."));
        // Reworking one leaves it out of the list and starts from its description.
        let light = &b["locations"][0];
        let m = chat_messages(Kind::Location, &json!({}), &b, Some(light), "", &[json!({ "role": "user", "content": "Older." })]);
        assert!(!m[0].content.clone().contains("- The Light"));
        assert_eq!(m[1].content, "Name: The Light\nDescription: The lighthouse on the point.");

        let d = json!({
            "name": "St Bride's, the drowned chapel", "kind": "a drowned chapel", "description": "Under the bay since the flood.",
            "senses": "Green light, bells at low tide.", "details": ["a bell rope", "", "pews furred with weed."],
            "people": [{ "with": "Jo", "is": "where her mother is buried" }, { "with": "Beth", "is": "" }],
        });
        let e = place_from_fields(&crate::model::answers::read(&d.to_string()).unwrap(), &Bible::read(&b));
        assert_eq!(e["name"], "St Bride's");
        assert_eq!(
            e["description"],
            "A drowned chapel. Under the bay since the flood.\nSenses: Green light, bells at low tide.\nDetails: a bell rope; pews furred with weed.\nPeople: Jo Bhaer (where her mother is buried); Beth."
        );
    }

    #[test]
    fn a_long_chat_keeps_its_opening_and_latest_turns() {
        let mut h = vec![json!({ "role": "user", "content": "A smuggler." })];
        for i in 0..20 {
            h.push(json!({ "role": "assistant", "content": format!("Draft {i}: {}", "x".repeat(900)) }));
            h.push(json!({ "role": "user", "content": format!("Change {i}") }));
        }
        let m = trimmed(&h);
        assert_eq!(m[0].content, "A smuggler.");
        assert_eq!(m[1].role, Role::Assistant);
        assert_eq!(m.last().unwrap().content, "Change 19");
        let total: usize = m.iter().map(|x| x.content.len()).sum();
        assert!(total <= HISTORY);
    }

    #[test]
    fn fields_are_cleaned_and_matched_to_the_cast() {
        let d = json!({
            "name": " Sallie Gardiner, the smuggler ", "role": "smuggler", "description": "Owes the club.", "look": "", "voice": "Clipped.",
            "lines": ["“Not tonight.”", "", "\"Pay me first.\""], "arc": "",
            "relationships": [{ "with": "Jo", "is": "Jo, old friend." }, { "with": "Sallie Gardiner", "is": "herself" }, { "with": "Laurie", "is": "creditor" }],
        });
        let e = entry_from_fields(&crate::model::answers::read(&d.to_string()).unwrap(), &Bible::read(&bible()));
        assert_eq!(e["name"], "Sallie Gardiner");
        assert_eq!(e["lines"], json!(["Not tonight.", "Pay me first."]));
        assert_eq!(e["relationships"], json!([{ "with": "Jo Bhaer", "is": "old friend" }, { "with": "Laurie", "is": "creditor" }]));
    }
}
