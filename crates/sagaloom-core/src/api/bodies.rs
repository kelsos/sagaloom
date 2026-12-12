//! What the UI sends to each endpoint. Every field is read leniently, as the
//! book files are: a missing or mistyped field reads as empty rather than
//! refusing the request.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::domain::lenient;

/// A strings array as written, or `None` when there's no array at all, so
/// "none chosen" stays apart from "no limit".
fn some_strings<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<String>>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Array(items) => Some(items.into_iter().filter_map(|v| v.as_str().map(String::from)).collect()),
        _ => None,
    })
}

/// A model call with nothing else to say. `fresh` asks again rather than
/// returning a kept result.
#[derive(Debug, Default, Deserialize)]
pub(super) struct Ask {
    #[serde(default, deserialize_with = "lenient::string")]
    pub model: String,
    #[serde(default, deserialize_with = "lenient::flag")]
    pub fresh: bool,
}

/// A chat turn: the conversation so far, as the UI keeps it.
#[derive(Debug, Default, Deserialize)]
pub(super) struct Chat {
    #[serde(default, deserialize_with = "lenient::string")]
    pub model: String,
    #[serde(default, deserialize_with = "lenient::items")]
    pub messages: Vec<Value>,
    /// A character chat's: who it's about, and what kind of entry.
    #[serde(default, deserialize_with = "lenient::string")]
    pub about: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub kind: String,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct WikiRead {
    #[serde(default, deserialize_with = "lenient::string")]
    pub model: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub wiki: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub title: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub kind: String,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct CharacterFields {
    #[serde(default, deserialize_with = "lenient::string")]
    pub model: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub kind: String,
    #[serde(default, deserialize_with = "lenient::strings")]
    pub drafts: Vec<String>,
}

/// An entry to act on by name: a tidy, or names suggested for one.
#[derive(Debug, Default, Deserialize)]
pub(super) struct Entry {
    #[serde(default, deserialize_with = "lenient::string")]
    pub model: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub kind: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub name: String,
    /// What a name is for, when asking for names.
    #[serde(default, rename = "for", deserialize_with = "lenient::string")]
    pub purpose: String,
}

/// A label for a snapshot or a kept draft.
#[derive(Debug, Default, Deserialize)]
pub(super) struct Label {
    #[serde(default, deserialize_with = "lenient::string")]
    pub label: String,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Notes {
    #[serde(default, deserialize_with = "lenient::string")]
    pub notes: String,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Content {
    #[serde(default, deserialize_with = "lenient::string")]
    pub content: String,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct SplitAt {
    #[serde(default, deserialize_with = "lenient::some_f64")]
    pub at: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Milestone {
    #[serde(default, deserialize_with = "lenient::string")]
    pub name: String,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Rename {
    #[serde(default, deserialize_with = "lenient::string")]
    pub from: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub to: String,
    #[serde(default, deserialize_with = "lenient::flag")]
    pub apply: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Replace {
    #[serde(default, deserialize_with = "lenient::string")]
    pub find: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub with: String,
    #[serde(default, deserialize_with = "lenient::flag")]
    pub match_case: bool,
    #[serde(default, deserialize_with = "lenient::flag")]
    pub whole_words: bool,
    /// The chapters to search; every chapter when absent.
    #[serde(default, deserialize_with = "some_strings")]
    pub chapters: Option<Vec<String>>,
    #[serde(default, deserialize_with = "lenient::flag")]
    pub apply: bool,
}

/// A suggestion to fix with the author's notes, and where it goes.
#[derive(Debug, Default, Deserialize)]
pub(super) struct FixDraft {
    #[serde(default, deserialize_with = "lenient::string")]
    pub model: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub draft: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub notes: String,
    #[serde(default, deserialize_with = "lenient::some_f64")]
    pub start: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Refine {
    #[serde(default, deserialize_with = "lenient::string")]
    pub model: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub notes: String,
    #[serde(default, deserialize_with = "lenient::count")]
    pub target_chapters: Option<u64>,
}

/// The picture book's visual bible: the characters named so far.
#[derive(Debug, Default, Deserialize)]
pub(super) struct PlanVisual {
    #[serde(default, deserialize_with = "lenient::string")]
    pub model: String,
    #[serde(default, deserialize_with = "lenient::items")]
    pub characters: Vec<Named>,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Named {
    #[serde(default, deserialize_with = "lenient::string")]
    pub name: String,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Design {
    #[serde(default, deserialize_with = "lenient::string")]
    pub model: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub brief: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Fold {
    #[serde(default, deserialize_with = "lenient::string")]
    pub model: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub chapter_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mistyped_fields_read_as_empty() {
        let r: Replace = serde_json::from_value(json!({ "find": 5, "matchCase": "yes", "chapters": "all", "apply": true })).unwrap();
        assert_eq!(r.find, "5");
        assert!(!r.match_case, "only true is true");
        assert_eq!(r.chapters, None, "no array means every chapter");
        assert!(r.apply);
        let r: Replace = serde_json::from_value(json!({ "chapters": ["a", 1] })).unwrap();
        assert_eq!(r.chapters, Some(vec!["a".to_string()]));
        let a: Ask = serde_json::from_value(json!({ "model": null, "fresh": 1 })).unwrap();
        assert_eq!((a.model.as_str(), a.fresh), ("", false));
        let f: Refine = serde_json::from_value(json!({ "targetChapters": "12" })).unwrap();
        assert_eq!(f.target_chapters, Some(12));
        let e: Entry = serde_json::from_value(json!({ "for": "a tavern" })).unwrap();
        assert_eq!(e.purpose, "a tavern");
    }
}
