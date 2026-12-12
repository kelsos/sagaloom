//! A chapter as `outline.json` keeps it, and the outline that holds them.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};

use super::lenient;

/// A chapter's plan and bookkeeping. Its prose lives in its own file; a whole
/// book read for export carries it in `content`. Fields this build doesn't
/// know are kept and written back as they were.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    #[serde(default, deserialize_with = "lenient::string")]
    pub id: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub title: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub summary: String,
    #[serde(default, deserialize_with = "lenient::strings")]
    pub beats: Vec<String>,
    #[serde(default, deserialize_with = "lenient::string")]
    pub act_id: String,
    #[serde(default, deserialize_with = "lenient::string")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub status: String,
    #[serde(default = "zero", deserialize_with = "lenient::number")]
    #[cfg_attr(test, ts(as = "Option<f64>", optional))]
    pub word_target: Number,
    /// Words of prose the recap was written from.
    #[serde(default = "zero", deserialize_with = "lenient::number")]
    #[cfg_attr(test, ts(as = "Option<f64>", optional))]
    pub summarized_words: Number,
    /// One hash per paragraph of the prose the recap was written from.
    #[serde(default, deserialize_with = "lenient::strings", skip_serializing_if = "Vec::is_empty")]
    pub summarized_print: Vec<String>,
    /// The recap of each stretch, kept so an unchanged stretch isn't read again.
    #[serde(default, deserialize_with = "lenient::items", skip_serializing_if = "Vec::is_empty")]
    pub recap_parts: Vec<PartRecap>,
    /// What happens in the chapter, written from its text.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub recap: String,
    /// Words of prose the summary and beats were last set against.
    #[serde(default, deserialize_with = "lenient::some_number", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub summary_words: Option<Number>,
    /// Whose point of view it's told from: a character's name.
    #[serde(default, deserialize_with = "lenient::string")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub pov: String,
    /// When in the story it happens, in the author's words.
    #[serde(default, deserialize_with = "lenient::string")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub when: String,
    #[serde(default, deserialize_with = "lenient::string")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub art: String,
    #[serde(default, deserialize_with = "lenient::string")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub art_prompt: String,
    /// Where its card sits on the board; null until it's moved.
    #[serde(default, deserialize_with = "lenient::only_number")]
    pub x: Option<Number>,
    #[serde(default, deserialize_with = "lenient::only_number")]
    pub y: Option<Number>,
    /// The prose, only in a whole book read for export or reading.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    pub content: String,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

/// One stretch of a long chapter (see `memory::parts`) and its recap, kept
/// so a stretch already recapped isn't read again, and so writing late in
/// the chapter can be told what happened early in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PartRecap {
    /// A hash of the stretch's text (`memory::part_print`).
    #[serde(default, deserialize_with = "lenient::string")]
    pub print: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub recap: String,
}

/// An act: a run of chapters with a heading on the board. Fields this build
/// doesn't know are kept and written back as they were.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Act {
    #[serde(default, deserialize_with = "lenient::string")]
    pub id: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub title: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub subtitle: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub color: String,
    /// What happens in the act, written from its chapters' recaps once each
    /// has one; told in place of them when the story so far runs long.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub recap: String,
    /// A hash of the chapter recaps `recap` was written from
    /// (`memory::act_print`): when they change, it's out of date.
    #[serde(default, deserialize_with = "lenient::string", skip_serializing_if = "String::is_empty")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub recap_print: String,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

/// `outline.json`: the acts and the chapters, in reading order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Outline {
    #[serde(default, deserialize_with = "lenient::items")]
    pub acts: Vec<Act>,
    #[serde(default, deserialize_with = "lenient::items")]
    pub chapters: Vec<Chapter>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

fn zero() -> Number {
    Number::from(0)
}

impl Default for Chapter {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            summary: String::new(),
            beats: Vec::new(),
            act_id: String::new(),
            status: String::new(),
            word_target: zero(),
            summarized_words: zero(),
            summarized_print: Vec::new(),
            recap_parts: Vec::new(),
            recap: String::new(),
            summary_words: None,
            pov: String::new(),
            when: String::new(),
            art: String::new(),
            art_prompt: String::new(),
            x: None,
            y: None,
            content: String::new(),
            rest: Map::new(),
        }
    }
}

impl Chapter {
    /// Read a chapter however it was written; anything but an object is an
    /// empty chapter.
    pub fn read(v: &Value) -> Self {
        serde_json::from_value(v.clone()).unwrap_or_default()
    }

    /// As JSON, for the places that still pass chapters around as values.
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or_default()
    }

    /// A number field as JS's `+x` would read it.
    pub fn words_summarized(&self) -> f64 {
        self.summarized_words.as_f64().unwrap_or(0.0)
    }
}

impl Outline {
    /// Read an outline however it was written. Chapters that aren't objects
    /// are left out.
    pub fn read(v: &Value) -> Self {
        serde_json::from_value(v.clone()).unwrap_or_default()
    }

    /// As JSON, for the places that still pass the outline around as a value.
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or_default()
    }

    /// As outline.json keeps it:
    /// at least one act (the four default ones if none), each with an id,
    /// title and colour; each chapter with an id, title, act and status, and
    /// no prose, which lives in the chapter files. Fields it doesn't know are
    /// kept.
    pub fn normalized(mut self) -> Self {
        use crate::store::{ACT_COLORS, default_acts, new_id, valid_id};
        if self.acts.is_empty() {
            self.acts = Outline::read(&serde_json::json!({ "acts": default_acts() })).acts;
        }
        for (i, a) in self.acts.iter_mut().enumerate() {
            if !valid_id(&a.id) {
                a.id = format!("act-{}", i + 1);
            }
            if a.title.is_empty() {
                a.title = format!("Act {}", i + 1);
            }
            if a.color.is_empty() {
                a.color = ACT_COLORS[i % ACT_COLORS.len()].to_string();
            }
        }
        let first_act = self.acts[0].id.clone();
        for c in &mut self.chapters {
            c.content.clear();
            if !valid_id(&c.id) {
                c.id = new_id("ch");
            }
            for (field, default) in [(&mut c.title, "Untitled chapter"), (&mut c.act_id, first_act.as_str()), (&mut c.status, "planned")] {
                if field.is_empty() {
                    *field = default.to_string();
                }
            }
        }
        self
    }

    /// The chapter with this id.
    pub fn chapter(&self, id: &str) -> Option<&Chapter> {
        self.chapters.iter().find(|c| c.id == id)
    }

    /// The chapters before the one with this id, or all of them when no
    /// chapter has it.
    pub fn before(&self, id: &str) -> &[Chapter] {
        let end = self.chapters.iter().position(|c| c.id == id).unwrap_or(self.chapters.len());
        &self.chapters[..end]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_chapter_keeps_what_it_doesnt_know() {
        let raw = json!({ "id": "ch-1", "title": "Playing Pilgrims", "mood": "grim", "marginNotes": [{ "id": "n1" }] });
        let c = Chapter::read(&raw);
        assert_eq!(c.title, "Playing Pilgrims");
        let back = c.to_value();
        assert_eq!(back["mood"], "grim");
        assert_eq!(back["marginNotes"][0]["id"], "n1");
    }

    #[test]
    fn a_chapter_written_by_hand_reads_without_failing() {
        let raw = json!({ "id": 7, "title": null, "beats": ["Jo sells her hair", 2, { "x": 1 }], "wordTarget": "3000", "x": "12", "recapParts": [{ "print": "ab", "recap": "Jo." }, 4] });
        let c = Chapter::read(&raw);
        assert_eq!(c.id, "7");
        assert_eq!(c.title, "");
        assert_eq!(c.beats, ["Jo sells her hair", "2"]);
        assert_eq!(c.word_target, Number::from(3000));
        assert_eq!(c.x, None, "a position must be a number");
        assert_eq!(c.recap_parts, [PartRecap { print: "ab".into(), recap: "Jo.".into() }]);
        assert_eq!(Chapter::read(&json!("Playing Pilgrims")), Chapter::default());
    }

    #[test]
    fn numbers_stay_as_written() {
        let c = Chapter::read(&json!({ "wordTarget": 2500.5, "summarizedWords": 1200 }));
        assert_eq!(c.to_value()["wordTarget"], json!(2500.5));
        assert_eq!(c.to_value()["summarizedWords"], json!(1200));
    }

    #[test]
    fn an_outline_finds_chapters_and_what_comes_before() {
        let o = Outline::read(&json!({ "acts": [{ "id": "act-1" }], "chapters": [{ "id": "a" }, "junk", { "id": "b" }, { "id": "c" }] }));
        assert_eq!(o.chapters.len(), 3);
        assert_eq!(o.before("c").iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(o.before("zzz").len(), 3);
        assert!(o.chapter("b").is_some());
        assert_eq!(o.acts[0].id, "act-1");
    }

    #[test]
    fn a_normalized_outline_has_its_acts_filled_in_and_keeps_what_it_does_not_know() {
        let o = Outline::read(&json!({
            "acts": [{ "id": "../x", "title": "" }, { "id": "act-spring", "title": "Spring", "color": "teal", "mood": "warm" }],
            "chapters": [{ "title": "", "content": "Jo wrote." }],
            "boardZoom": 2,
        }))
        .normalized();
        assert_eq!((o.acts[0].id.as_str(), o.acts[0].title.as_str(), o.acts[0].color.as_str()), ("act-1", "Act 1", "violet"));
        assert_eq!(o.acts[1].rest["mood"], "warm");
        let c = &o.chapters[0];
        assert_eq!(
            (c.title.as_str(), c.act_id.as_str(), c.status.as_str(), c.content.as_str()),
            ("Untitled chapter", "act-1", "planned", "")
        );
        assert!(c.id.starts_with("ch-"));
        assert_eq!(o.to_value()["boardZoom"], 2);
        assert_eq!(Outline::default().normalized().acts.len(), 4, "the default acts when there are none");
    }
}
