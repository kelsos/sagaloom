//! The story bible (`bible.json`): characters, places, lore, the timeline
//! and the plot threads.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::lenient;

/// A character, a location or a named piece of lore. Fields this build
/// doesn't know are kept and written back as they were.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    #[serde(default, deserialize_with = "lenient::string")]
    pub name: String,
    /// Other names the text uses for them: nicknames, titles, "the writer".
    #[serde(default, deserialize_with = "lenient::strings", skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub role: String,
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub arc: String,
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub look: String,
    /// Characters only: who else matters to them, and how.
    #[serde(default, deserialize_with = "lenient::items", skip_serializing_if = "Vec::is_empty")]
    pub relationships: Vec<Relationship>,
    /// Sent to the model with every request, whether or not the scene names it.
    #[serde(default, deserialize_with = "lenient::flag", skip_serializing_if = "std::ops::Not::not")]
    pub always: bool,
    /// Fan fiction: how this story's version differs from canon.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub divergence: String,
    /// Characters only: how they speak.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub voice: String,
    /// Characters only: a few lines they'd say, as examples of their voice.
    #[serde(default, deserialize_with = "lenient::strings", skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    /// Pages its facts were imported from (wikis are CC BY-SA).
    #[serde(default, deserialize_with = "lenient::strings", skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
    /// What becomes true in a chapter and stays so.
    #[serde(default, deserialize_with = "lenient::items", skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
    /// Characters only: the chapter (by id) they first come into the story
    /// in. Empty: the first chapter whose plan names them (see
    /// `relevance::entrance`).
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub enters: String,
    /// Characters only: where they stand by the end of each chapter, by chapter id.
    #[serde(default, deserialize_with = "lenient::object", skip_serializing_if = "Map::is_empty")]
    #[cfg_attr(test, ts(type = "Record<string, string>", optional))]
    pub arc_steps: Map<String, Value>,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

/// Who else matters to a character: `with` is a name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Relationship {
    #[serde(default, deserialize_with = "lenient::string")]
    pub with: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub is: String,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

/// Something about an entry that becomes true in `chapter` (an id) and
/// holds from then on. `since` and `now` are only set on a bible read as of
/// a chapter (`relevance::as_of`), never stored.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Change {
    #[serde(default, deserialize_with = "lenient::string")]
    pub chapter: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub fact: String,
    /// The title of the chapter it became true in.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub since: String,
    /// It becomes true in the chapter being read.
    #[serde(default, deserialize_with = "lenient::flag", skip_serializing_if = "std::ops::Not::not")]
    pub now: bool,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

/// A rule of the world. Older books store lore as plain strings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(untagged)]
pub enum Lore {
    Text(String),
    Entry(Box<Entry>),
}

/// Something that happened, in story order. `chapter` ties it to one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct TimelineEvent {
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub when: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub what: String,
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub chapter: String,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

/// A plot thread: a mystery, a promise, a relationship that changes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Thread {
    #[serde(default, deserialize_with = "lenient::string")]
    pub id: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub name: String,
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// What each chapter does with it, by chapter id: setup, advance or payoff.
    #[serde(default, deserialize_with = "lenient::object")]
    #[cfg_attr(test, ts(type = "Record<string, 'setup' | 'advance' | 'payoff'>"))]
    pub chapters: Map<String, Value>,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

/// Someone the bible has who hasn't come into the story yet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NotYet {
    pub name: String,
    /// The title of the chapter they come in.
    pub enters: String,
    /// What prose may call them, lower case, to spot them named elsewhere.
    pub terms: Vec<String>,
}

/// `bible.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Bible {
    #[serde(default, deserialize_with = "lenient::items")]
    pub characters: Vec<Entry>,
    #[serde(default, deserialize_with = "lenient::items")]
    pub locations: Vec<Entry>,
    /// Fan fiction: what it's fan fiction of. Empty for an original story.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub fandom: String,
    /// Fan fiction: where this story departs from canon, as a whole.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub divergence: String,
    #[serde(default, deserialize_with = "lenient::items", skip_serializing_if = "Vec::is_empty")]
    pub lore: Vec<Lore>,
    #[serde(default, deserialize_with = "lenient::strings")]
    pub themes: Vec<String>,
    #[serde(default, deserialize_with = "lenient::items", skip_serializing_if = "Vec::is_empty")]
    pub timeline: Vec<TimelineEvent>,
    #[serde(default, deserialize_with = "lenient::items", skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<Thread>,
    #[serde(default, deserialize_with = "lenient::string")]
    pub style_guide: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub tone: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub running_summary: String,
    /// The wiki characters and places are imported from: "harrypotter.fandom.com".
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub wiki: String,
    /// Picture books: the look of the pictures, and their colours.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub visual_style: String,
    #[serde(default, deserialize_with = "lenient::strings", skip_serializing_if = "Vec::is_empty")]
    pub palette: Vec<String>,
    /// Picture books: a line that comes back, spread after spread.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub refrain: String,
    /// Characters who haven't come into the story by the chapter being
    /// written, worked out for it (`relevance::as_of`), never stored.
    #[serde(skip)]
    #[cfg_attr(test, ts(skip))]
    pub not_yet: Vec<NotYet>,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

impl Entry {
    /// Read an entry however it was written.
    pub fn read(v: &Value) -> Self {
        serde_json::from_value(v.clone()).unwrap_or_default()
    }

    /// Where a character stands by the end of a chapter, or "".
    pub fn arc_step(&self, chapter: &str) -> &str {
        self.arc_steps.get(chapter).and_then(Value::as_str).unwrap_or("")
    }
}

impl Lore {
    /// The entry, when it's more than a line of text.
    pub fn entry(&self) -> Option<&Entry> {
        match self {
            Lore::Entry(e) => Some(e.as_ref()),
            Lore::Text(_) => None,
        }
    }

    pub fn entry_mut(&mut self) -> Option<&mut Entry> {
        match self {
            Lore::Entry(e) => Some(e.as_mut()),
            Lore::Text(_) => None,
        }
    }
}

impl Thread {
    /// What a chapter does with the thread, if anything.
    pub fn role(&self, chapter: &str) -> Option<&str> {
        self.chapters.get(chapter).and_then(Value::as_str)
    }
}

impl Bible {
    /// Read a bible however it was written.
    pub fn read(v: &Value) -> Self {
        serde_json::from_value(v.clone()).unwrap_or_default()
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or_default()
    }

    /// The character with this name.
    pub fn character(&self, name: &str) -> Option<&Entry> {
        self.characters.iter().find(|c| c.name == name)
    }

    /// Characters, locations and named lore, in that order.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.characters.iter().chain(&self.locations).chain(self.lore.iter().filter_map(Lore::entry))
    }

    pub fn entries_mut(&mut self) -> impl Iterator<Item = &mut Entry> {
        self.characters.iter_mut().chain(&mut self.locations).chain(self.lore.iter_mut().filter_map(Lore::entry_mut))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_bible_keeps_what_it_doesnt_know_and_leaves_out_what_it_never_had() {
        let raw = json!({
            "characters": [{ "name": "Jo", "temper": "quick", "relationships": [{ "with": "Laurie", "is": "best friend", "since": 1868 }] }],
            "locations": [{ "name": "The garret" }],
            "lore": ["Nobody reads Jo's letters.", { "name": "The Pickwick Club", "description": "Meets in the garret." }],
            "themes": ["Work"], "styleGuide": "", "tone": "warm", "runningSummary": "", "palette": ["#fff"],
        });
        let b = Bible::read(&raw);
        assert_eq!(b.characters[0].rest["temper"], "quick");
        assert_eq!(b.lore.len(), 2);
        assert_eq!(b.to_value(), raw, "a bible written back is the bible read");
    }

    #[test]
    fn a_bible_written_by_hand_reads_without_failing() {
        let b = Bible::read(&json!({
            "characters": [{ "name": "Jo", "always": "yes", "aliases": "Josephine", "arcSteps": { "a": "Writes.", "b": 3 } }, "Meg", 4],
            "threads": [{ "name": "The ledger", "chapters": { "a": "setup" } }],
            "themes": "Work",
        }));
        assert_eq!(b.characters.len(), 1);
        let jo = &b.characters[0];
        assert!(!jo.always, "only true is true");
        assert!(jo.aliases.is_empty());
        assert_eq!((jo.arc_step("a"), jo.arc_step("b"), jo.arc_step("z")), ("Writes.", "", ""));
        assert_eq!(b.threads[0].role("a"), Some("setup"));
        assert!(b.themes.is_empty());
        assert_eq!(Bible::read(&json!([1, 2])), Bible::default());
    }
}
