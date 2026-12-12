//! book.json: what a book is (title, kind, premise, voice) rather than what's
//! in it.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};

use super::lenient;
use crate::kinds::{self, AgeBand, Kind};

fn zero() -> Number {
    Number::from(0)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    #[serde(default, deserialize_with = "lenient::string")]
    pub id: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub title: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub author: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub genre: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub premise: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub synopsis: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub pov: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub tense: String,
    /// "novel" or "picture"; anything else reads as a novel.
    #[serde(default, deserialize_with = "lenient::string")]
    #[cfg_attr(test, ts(type = "\"novel\" | \"picture\""))]
    pub kind: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub age_band: String,
    #[serde(default = "zero", deserialize_with = "lenient::number")]
    #[cfg_attr(test, ts(as = "f64"))]
    pub word_target: Number,
    #[serde(default, deserialize_with = "lenient::string")]
    pub created_at: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub updated_at: String,
    #[serde(default, deserialize_with = "lenient::some_number", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(as = "Option<f64>", optional))]
    pub format_version: Option<Number>,
    #[serde(default, deserialize_with = "lenient::some_number", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(as = "Option<f64>", optional))]
    pub outline_built_answers: Option<Number>,
    /// The language the book is written in, as a tag ("el", "pt-BR").
    /// Empty is English.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub language: String,
    /// The author's own labels, for finding it in the library: "series: Low Light", "draft".
    #[serde(default, deserialize_with = "lenient::strings", skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(test, ts(as = "Option<Vec<String>>", optional))]
    pub tags: Vec<String>,
    /// A length to reach by a date ("2027-03-01"), for a daily target.
    /// The UI clears it by sending null.
    #[serde(default, deserialize_with = "deadline", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(as = "Option<Option<Deadline>>", optional))]
    pub deadline: Option<Deadline>,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Deadline {
    #[serde(default = "zero", deserialize_with = "lenient::number")]
    #[cfg_attr(test, ts(as = "f64"))]
    pub words: Number,
    #[serde(default, deserialize_with = "lenient::string")]
    pub by: String,
}

fn deadline<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Deadline>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).ok())
}

impl Default for Meta {
    fn default() -> Self {
        Meta::read(&Value::Object(Map::new()))
    }
}

impl Meta {
    /// Read from book.json; anything but an object reads as an empty book.
    pub fn read(v: &Value) -> Self {
        let v = if v.is_object() { v.clone() } else { Value::Object(Map::new()) };
        serde_json::from_value(v).expect("every field of Meta reads from any JSON")
    }

    pub fn kind(&self) -> &'static Kind {
        kinds::kind_by_id(&self.kind)
    }

    pub fn is_picture(&self) -> bool {
        self.kind().illustrated
    }

    /// A picture book's age band; the middle one when unset.
    pub fn age_band(&self) -> Option<AgeBand> {
        self.is_picture().then(|| kinds::age_band_by_id(&self.age_band))
    }

    /// How many words in each unit (chapter or spread).
    pub fn unit_words(&self) -> u32 {
        self.age_band().map(|b| b.words).unwrap_or(self.kind().unit_words)
    }

    /// The book's format version, 0 for one written before versions.
    pub fn format_version(&self) -> u64 {
        self.format_version.as_ref().and_then(Number::as_u64).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn meta_reads_leniently_and_keeps_what_it_does_not_know() {
        let v = json!({ "id": "b1", "title": 7, "kind": "picture", "wordTarget": "800", "deadline": "soon", "series": "Low Light" });
        let m = Meta::read(&v);
        assert_eq!((m.id.as_str(), m.title.as_str()), ("b1", "7"));
        assert!(m.is_picture());
        assert_eq!(m.word_target.as_u64(), Some(800));
        assert_eq!(m.deadline, None, "a deadline that isn't one is dropped");
        assert_eq!(serde_json::to_value(&m).unwrap()["series"], "Low Light");
    }

    #[test]
    fn an_unknown_kind_is_a_novel() {
        let m = Meta::read(&json!({ "kind": "zine" }));
        assert!(!m.is_picture());
        assert_eq!(m.age_band(), None);
    }
}
