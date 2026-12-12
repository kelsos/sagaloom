//! What the model answers, typed: one struct for each schema in
//! [`crate::model::schemas`]. Providers that can enforce a schema hold the model to
//! it; the others are read as tolerantly as book files are, so a field of
//! the wrong type reads as empty. Only an answer that isn't a JSON object at
//! all fails, with an error the author can act on, instead of passing as
//! an empty answer.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::domain::{Relationship, lenient};
use crate::json::parse_loose;
use crate::{Error, Result};

/// Read a model's answer as `T`.
pub fn read<T: DeserializeOwned>(text: &str) -> Result<T> {
    parse_loose(text).filter(serde_json::Value::is_object).and_then(|v| serde_json::from_value(v).ok()).ok_or_else(|| {
        Error::Upstream("Couldn't read the model's answer: it wasn't in the form asked for. Try again, or use a bigger model.".into())
    })
}

/// A 1-based position the model gave, as an index into a list of `len`.
pub fn index(n: Option<u64>, len: usize) -> Option<usize> {
    n.and_then(|n| (n as usize).checked_sub(1)).filter(|i| *i < len)
}

/// Declares an answer struct whose every field reads tolerantly and falls
/// back to its default.
macro_rules! answer {
    ($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $field:ident : $ty:ty = $how:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub struct $name {
            $($(#[$fm])* #[serde(default, deserialize_with = $how)] pub $field: $ty,)*
        }
    };
}

answer!(
    /// `SUMMARY`: a chapter's or a stretch's recap.
    Summary { summary: String = "lenient::string" }
);
answer!(
    /// `TIDY`: an entry's description, rewritten.
    Tidy { description: String = "lenient::string" }
);
answer!(
    /// `KIT_PIECE`: one piece of a submission kit.
    KitPiece { text: String = "lenient::string" }
);
answer!(
    /// `NAMES`: names for a new character or place.
    Names { names: Vec<String> = "lenient::strings" }
);
answer!(
    /// `VERSIONS`: other ways to write a passage.
    Versions { versions: Vec<String> = "lenient::strings" }
);
answer!(
    /// `CHAPTER_PLAN`: a chapter's summary and beats, read from its text.
    ChapterPlan { summary: String = "lenient::string", beats: Vec<String> = "lenient::strings" }
);
answer!(
    /// `INTERVIEW`: what the latest answer settled, said back, and the next question.
    Question {
        noted: Vec<Noted> = "lenient::items",
        read_back: String = "lenient::string",
        question: String = "lenient::string",
        area: String = "lenient::string",
        options: Vec<String> = "lenient::strings",
    }
);
answer!(Noted { area: String = "lenient::string", fact: String = "lenient::string" });
answer!(
    /// `WHAT_IF`: directions the story could take from here.
    WhatIf { directions: Vec<Direction> = "lenient::items" }
);
answer!(Direction { title: String = "lenient::string", what: String = "lenient::string" });
answer!(
    /// `SPREAD_PLAN`: a picture book, a spread at a time.
    SpreadPlan { refrain: String = "lenient::string", synopsis: String = "lenient::string", spreads: Vec<Spread> = "lenient::items" }
);
answer!(Spread { n: Option<u64> = "lenient::count", title: String = "lenient::string", text: String = "lenient::string", art: String = "lenient::string" });
answer!(
    /// `OUTLINE` and `refined_outline`: a book's acts and chapters, planned.
    /// A refined plan goes to the author and comes back in this shape when
    /// accepted.
    OutlinePlan {
        #[serde(skip_serializing_if = "String::is_empty")]
        synopsis: String = "lenient::string",
        acts: Vec<PlannedAct> = "lenient::items",
        chapters: Vec<Planned> = "lenient::items",
    }
);
answer!(PlannedAct { n: Option<u64> = "lenient::count", title: String = "lenient::string" });
answer!(
    /// A chapter as planned, or a picture book's spread. `act` is 1-based.
    Planned {
        title: String = "lenient::string",
        summary: String = "lenient::string",
        beats: Vec<String> = "lenient::strings",
        act: Option<u64> = "lenient::count",
        #[serde(skip_serializing_if = "String::is_empty")]
        art: String = "lenient::string",
    }
);
answer!(
    /// `BIBLE_UPDATES`: what a chapter says about the bible's entries,
    /// sentence by sentence, and what happens in it.
    BibleUpdates { sentences: Vec<SaidFacts> = "lenient::items", events: Vec<Event> = "lenient::items" }
);
answer!(SaidFacts { n: Option<u64> = "lenient::count", facts: Vec<UpdateFact> = "lenient::items" });
answer!(
    /// A fact about `about`; `change` when the chapter makes it true.
    UpdateFact {
        about: String = "lenient::string",
        kind: String = "lenient::string",
        fact: String = "lenient::string",
        change: bool = "lenient::flag"
    }
);
answer!(Event { when: String = "lenient::string", what: String = "lenient::string" });
answer!(
    /// `WIKI_FACTS`: what a wiki page's prose says, sentence by sentence, and
    /// how its subject speaks.
    WikiFacts { sentences: Vec<NumberedFacts> = "lenient::items", voice: String = "lenient::string" }
);
answer!(NumberedFacts { n: Option<u64> = "lenient::count", facts: Vec<String> = "lenient::strings" });
answer!(
    /// `WIKI_RELATIONS`: what each numbered person on the page is to its subject.
    WikiRelations { relationships: Vec<Related> = "lenient::items" }
);
answer!(Related { n: Option<u64> = "lenient::count", is: String = "lenient::string" });
answer!(
    /// `CHARACTER_FIELDS`: a character drafted in conversation, read into
    /// the bible's fields.
    CharacterFields {
        name: String = "lenient::string",
        role: String = "lenient::string",
        description: String = "lenient::string",
        look: String = "lenient::string",
        voice: String = "lenient::string",
        lines: Vec<String> = "lenient::strings",
        arc: String = "lenient::string",
        relationships: Vec<Relationship> = "lenient::items",
    }
);
answer!(
    /// `PLACE_FIELDS`: a place drafted in conversation.
    PlaceFields {
        name: String = "lenient::string",
        kind: String = "lenient::string",
        description: String = "lenient::string",
        senses: String = "lenient::string",
        details: Vec<String> = "lenient::strings",
        people: Vec<Relationship> = "lenient::items",
    }
);
answer!(
    /// `VOICE`: the author's voice, as rules with an example each.
    Voice { rules: Vec<VoiceRule> = "lenient::items" }
);
answer!(VoiceRule { rule: String = "lenient::string", example: String = "lenient::string" });
answer!(
    /// `POV`: whose inner thoughts a sentence tells, and the words that do.
    Pov { inner_words: String = "lenient::string", whose: String = "lenient::string" }
);
answer!(
    /// `CONTRADICTION`: whether a sentence breaks a fact.
    Contradiction {
        sentence_says: String = "lenient::string",
        fact_says: String = "lenient::string",
        contradiction: bool = "lenient::flag"
    }
);
answer!(
    /// `COMPATIBLE`: whether a sentence and a fact can both be true.
    Compatible {
        sentence_says: String = "lenient::string",
        fact_says: String = "lenient::string",
        /// `None` when the model didn't say.
        can_both_be_true: Option<bool> = "lenient::some_bool"
    }
);
answer!(
    /// `VOICE_FIT`: whether a line sounds like the character who says it.
    VoiceFit {
        heard: String = "lenient::string",
        /// `None` when the model didn't say.
        sounds_like_them: Option<bool> = "lenient::some_bool",
    }
);
answer!(
    /// `REPORT_CHECK`: the model report's yes/no question.
    ReportCheck { contradiction: Option<bool> = "lenient::some_bool" }
);
answer!(
    /// `REPORT_READ`: who and what the model report's passage names.
    ReportRead { people: Vec<NamedFact> = "lenient::items", places: Vec<NamedFact> = "lenient::items" }
);
answer!(NamedFact { name: String = "lenient::string", fact: String = "lenient::string" });
answer!(
    /// `VISUAL_BIBLE`: a picture book's style, palette and how each character looks.
    VisualBible { style: String = "lenient::string", palette: Vec<String> = "lenient::strings", characters: Vec<Look> = "lenient::items" }
);
answer!(Look { name: String = "lenient::string", look: String = "lenient::string" });
answer!(
    /// `FIXES`: exact text in a draft and what goes there instead.
    Fixes { changes: Vec<Fix> = "lenient::items" }
);
answer!(Fix { find: String = "lenient::string", replace: String = "lenient::string" });
answer!(
    /// `CONTINUITY`: the facts a chapter could break, and the sentences that break them.
    Continuity { facts: Vec<String> = "lenient::strings", issues: Vec<Issue> = "lenient::items" }
);
answer!(Issue { quote: String = "lenient::string", contradicts: String = "lenient::string", problem: String = "lenient::string" });
answer!(
    /// `CRITIQUE`: a first reader's notes, each on a numbered sentence.
    Critique { notes: Vec<Note> = "lenient::items", ending: Ending = "lenient::or_default" }
);
answer!(Note { kind: String = "lenient::string", sentence: Option<u64> = "lenient::count", note: String = "lenient::string" });
answer!(Ending { pull: String = "lenient::string", why: String = "lenient::string" });
answer!(
    /// `THREADS`: plot threads, each with what numbered chapters do with it.
    Threads { threads: Vec<ThreadFound> = "lenient::items" }
);
answer!(ThreadFound { name: String = "lenient::string", note: String = "lenient::string", chapters: Vec<ThreadStep> = "lenient::items" });
answer!(ThreadStep { n: Option<u64> = "lenient::count", role: String = "lenient::string" });
answer!(
    /// `THREAD_TOUCHES`: numbered threads a chapter's numbered sentences touch.
    Touches { touches: Vec<Touch> = "lenient::items" }
);
answer!(Touch { thread: Option<u64> = "lenient::count", role: String = "lenient::string", sentence: Option<u64> = "lenient::count" });
answer!(
    /// `arcs`: where each character stands at a chapter's end.
    Arcs { characters: Vec<Stands> = "lenient::items" }
);
answer!(Stands { name: String = "lenient::string", stands: String = "lenient::string", sentence: Option<u64> = "lenient::count" });
answer!(
    /// `speakers`: who says each numbered line.
    Speakers { lines: Vec<Spoken> = "lenient::items" }
);
answer!(Spoken { line: Option<u64> = "lenient::count", speaker: String = "lenient::string" });

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::schemas::{self, Schema};
    use serde_json::{Value, json};

    /// An answer that fills every field `schema` asks for: the first of an
    /// enum, 1 for numbers, true, and one item in every list.
    fn sample(schema: &Value) -> Value {
        if let Some(first) = schema["enum"].get(0) {
            return first.clone();
        }
        match schema["type"].as_str() {
            Some("object") => {
                Value::Object(schema["properties"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), sample(v))).collect())
            }
            Some("array") => json!([sample(&schema["items"])]),
            Some("integer") | Some("number") => json!(1),
            Some("boolean") => json!(true),
            _ => json!("s"),
        }
    }

    /// The answer struct reads every field the schema asks for, and has none it doesn't.
    fn reads_all<T: DeserializeOwned + Serialize>(schema: &Schema) {
        let full = sample(&schema.schema);
        let read: T = read(&full.to_string()).unwrap_or_else(|e| panic!("{}: {e}", schema.name));
        assert_eq!(serde_json::to_value(read).unwrap(), full, "{} and its answer struct differ", schema.name);
    }

    #[test]
    fn every_answer_reads_what_its_schema_asks_for() {
        let names = ["Jo".to_string()];
        reads_all::<Summary>(&schemas::SUMMARY);
        reads_all::<Tidy>(&schemas::TIDY);
        reads_all::<KitPiece>(&schemas::KIT_PIECE);
        reads_all::<Names>(&schemas::NAMES);
        reads_all::<Versions>(&schemas::VERSIONS);
        reads_all::<ChapterPlan>(&schemas::CHAPTER_PLAN);
        reads_all::<Question>(&schemas::INTERVIEW);
        reads_all::<WhatIf>(&schemas::WHAT_IF);
        reads_all::<SpreadPlan>(&schemas::SPREAD_PLAN);
        reads_all::<OutlinePlan>(&schemas::OUTLINE);
        reads_all::<OutlinePlan>(&schemas::REFINED_OUTLINE);
        reads_all::<BibleUpdates>(&schemas::BIBLE_UPDATES);
        reads_all::<WikiFacts>(&schemas::WIKI_FACTS);
        reads_all::<WikiRelations>(&schemas::WIKI_RELATIONS);
        reads_all::<CharacterFields>(&schemas::CHARACTER_FIELDS);
        reads_all::<PlaceFields>(&schemas::PLACE_FIELDS);
        reads_all::<Voice>(&schemas::VOICE);
        reads_all::<Pov>(&schemas::POV);
        reads_all::<Contradiction>(&schemas::CONTRADICTION);
        reads_all::<Compatible>(&schemas::COMPATIBLE);
        reads_all::<VoiceFit>(&schemas::VOICE_FIT);
        reads_all::<ReportCheck>(&schemas::REPORT_CHECK);
        reads_all::<ReportRead>(&schemas::REPORT_READ);
        reads_all::<VisualBible>(&schemas::VISUAL_BIBLE);
        reads_all::<Fixes>(&schemas::FIXES);
        reads_all::<Continuity>(&schemas::CONTINUITY);
        reads_all::<Critique>(&schemas::CRITIQUE);
        reads_all::<Threads>(&schemas::THREADS);
        reads_all::<Touches>(&schemas::THREAD_TOUCHES);
        reads_all::<Arcs>(&schemas::arcs(&names));
        reads_all::<Speakers>(&schemas::speakers(&names));
    }

    #[test]
    fn an_answer_that_isnt_json_fails_and_a_sloppy_one_reads() {
        assert!(read::<Summary>("I'm sorry, I can't summarise that.").is_err());
        assert!(read::<Summary>("[\"Jo writes.\"]").is_err(), "a list isn't the object asked for");
        let c: Critique =
            read(r#"{"notes":[{"kind":"pacing","sentence":"3","note":"Drags."},{"sentence":-1},"x"],"ending":"strong"}"#).unwrap();
        assert_eq!(c.notes.len(), 2);
        assert_eq!(c.notes[0].sentence, Some(3));
        assert_eq!(c.notes[1].sentence, None);
        assert_eq!(c.ending, Ending::default());
        assert_eq!(index(Some(1), 2), Some(0));
        assert_eq!(index(Some(0), 2), None);
        assert_eq!(index(Some(3), 2), None);
    }
}
