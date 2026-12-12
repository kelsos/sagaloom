//! JSON Schemas for every planning call, mirroring the shapes the prompts
//! ask for. Providers that support it constrain the model's output to the
//! schema (Ollama's `format`, OpenAI's `json_schema`, an Anthropic tool), so
//! a small local model can't wander off into prose or a different shape.
//!
//! Every object lists all its fields as required and allows no others: that
//! is what OpenAI's strict mode needs, and it gives Ollama the tightest
//! grammar. Size and range keywords (minItems, maximum) are avoided because
//! support for them varies between providers.

use std::sync::LazyLock;

use serde_json::{Value, json};

use crate::design;

/// A named schema; the name labels it for providers that want one.
pub struct Schema {
    pub name: &'static str,
    pub schema: Value,
}

impl Schema {
    /// Whether the call reads what's already there (a chapter, a wiki page,
    /// a draft) rather than inventing: those go at a cool temperature, where
    /// a small model sticks closer to the text it was given.
    pub fn reads(&self) -> bool {
        matches!(
            self.name,
            "running_summary"
                | "bible_updates"
                | "wiki_facts"
                | "wiki_relations"
                | "point_of_view"
                | "tidy"
                | "place_fields"
                | "character_fields"
                | "thread_touches"
                | "voice"
                | "report_check"
                | "report_read"
                | "plot_threads"
                | "continuity"
                | "contradiction"
                | "chapter_plan"
                | "voice_fit"
                | "draft_fixes"
        )
    }
}

/// An object whose listed properties are all required, and nothing else.
fn object(properties: Value) -> Value {
    let required: Vec<&String> = properties.as_object().unwrap().keys().collect();
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

fn string() -> Value {
    json!({ "type": "string" })
}

fn strings() -> Value {
    json!({ "type": "array", "items": string() })
}

fn array_of(item: Value) -> Value {
    json!({ "type": "array", "items": item })
}

fn acts() -> Value {
    array_of(object(json!({ "n": { "type": "integer" }, "title": string() })))
}

fn chapters() -> Value {
    array_of(object(json!({ "title": string(), "summary": string(), "beats": strings(), "act": { "type": "integer" } })))
}

macro_rules! schema {
    ($name:ident, $label:literal, $value:expr) => {
        pub static $name: LazyLock<Schema> = LazyLock::new(|| Schema { name: $label, schema: $value });
    };
}

/// The next interview turn. Notes may file under any of `areas`; the
/// question's area is limited to `open`, so a covered one isn't revisited
/// while others remain.
pub fn interview(areas: &[&str], open: &[&str]) -> Schema {
    Schema {
        name: "interview_turn",
        schema: object(json!({
            "noted": array_of(object(json!({ "area": { "type": "string", "enum": areas }, "fact": string() }))),
            "readBack": string(),
            "question": string(),
            "area": { "type": "string", "enum": open },
            "options": strings(),
        })),
    }
}

pub static INTERVIEW: LazyLock<Schema> = LazyLock::new(|| {
    let ids: Vec<&str> = crate::plan::interview::NOVEL.iter().map(|a| a.id).collect();
    interview(&ids, &ids)
});

schema!(OUTLINE, "book_outline", object(json!({ "synopsis": string(), "acts": acts(), "chapters": chapters() })));

/// A revised outline; with a `target` the chapter count is held to it.
pub fn refined_outline(target: Option<u64>) -> Schema {
    let mut chapters = chapters();
    if let Some(n) = target.filter(|n| *n > 0) {
        chapters["minItems"] = json!(n);
        chapters["maxItems"] = json!(n);
    }
    Schema { name: "refined_outline", schema: object(json!({ "acts": acts(), "chapters": chapters })) }
}

pub static REFINED_OUTLINE: LazyLock<Schema> = LazyLock::new(|| refined_outline(None));

schema!(
    SPREAD_PLAN,
    "spread_plan",
    object(json!({
        "refrain": string(),
        "synopsis": string(),
        "spreads": array_of(object(json!({ "n": { "type": "integer" }, "title": string(), "text": string(), "art": string() }))),
    }))
);

schema!(
    BIBLE,
    "story_bible",
    object(json!({
        "characters": array_of(object(json!({
            "name": string(),
            "role": { "type": "string", "enum": ["protagonist", "antagonist", "supporting"] },
            "description": string(),
            "arc": string(),
            "relationships": array_of(object(json!({ "with": string(), "is": string() }))),
        }))),
        "locations": array_of(object(json!({ "name": string(), "description": string() }))),
        "lore": array_of(object(json!({ "name": string(), "description": string() }))),
        "themes": strings(),
        "styleGuide": string(),
    }))
);

schema!(
    VISUAL_BIBLE,
    "visual_bible",
    object(json!({
        "style": string(),
        "palette": strings(),
        "characters": array_of(object(json!({ "name": string(), "look": string() }))),
    }))
);

schema!(SUMMARY, "running_summary", object(json!({ "summary": string() })));

schema!(
    BIBLE_UPDATES,
    "bible_updates",
    object(json!({
        "sentences": array_of(object(json!({
            "n": { "type": "integer" },
            "facts": array_of(object(json!({
                "about": string(),
                "kind": { "type": "string", "enum": ["character", "location", "rule"] },
                "fact": string(),
                "change": { "type": "boolean" },
            }))),
        }))),
        "events": array_of(object(json!({ "when": string(), "what": string() }))),
    }))
);

schema!(
    WIKI_FACTS,
    "wiki_facts",
    object(json!({ "sentences": array_of(object(json!({ "n": { "type": "integer" }, "facts": strings() }))), "voice": string() }))
);

schema!(
    WIKI_RELATIONS,
    "wiki_relations",
    object(json!({ "relationships": array_of(object(json!({ "n": { "type": "integer" }, "is": string() }))) }))
);

schema!(POV, "point_of_view", object(json!({ "innerWords": string(), "whose": string() })));

schema!(TIDY, "tidy", object(json!({ "description": string() })));

schema!(
    PLACE_FIELDS,
    "place_fields",
    object(json!({
        "name": string(), "kind": string(), "description": string(), "senses": string(), "details": strings(),
        "people": array_of(object(json!({ "with": string(), "is": string() }))),
    }))
);

schema!(
    CHARACTER_FIELDS,
    "character_fields",
    object(json!({
        "name": string(), "role": string(), "description": string(), "look": string(), "voice": string(),
        "lines": strings(), "arc": string(),
        "relationships": array_of(object(json!({ "with": string(), "is": string() }))),
    }))
);

schema!(
    THREAD_TOUCHES,
    "thread_touches",
    object(json!({
        "touches": array_of(object(json!({
            "thread": { "type": "integer" },
            "role": { "type": "string", "enum": ["setup", "advance", "payoff"] },
            "sentence": { "type": "integer" },
        }))),
    }))
);

schema!(
    CRITIQUE,
    "critique",
    object(json!({
        "notes": array_of(object(json!({
            "kind": { "type": "string", "enum": ["works", "pacing", "clarity", "interest", "dialogue", "character"] },
            "sentence": { "type": "integer" },
            "note": string(),
        }))),
        "ending": object(json!({
            "pull": { "type": "string", "enum": ["strong", "some", "weak"] },
            "why": string(),
        })),
    }))
);

schema!(
    VOICE,
    "voice",
    object(json!({
        "rules": array_of(object(json!({ "rule": string(), "example": string() }))),
    }))
);

/// Where each character stands at a chapter's end; `name` is limited to
/// the characters asked about.
pub fn arcs(names: &[String]) -> Schema {
    Schema {
        name: "arcs",
        schema: object(json!({
            "characters": array_of(object(json!({
                "name": { "type": "string", "enum": names },
                "stands": string(),
                "sentence": { "type": "integer" },
            }))),
        })),
    }
}

schema!(REPORT_CHECK, "report_check", object(json!({ "contradiction": { "type": "boolean" } })));

schema!(
    REPORT_READ,
    "report_read",
    object(json!({
        "people": array_of(object(json!({ "name": string(), "fact": string() }))),
        "places": array_of(object(json!({ "name": string(), "fact": string() }))),
    }))
);

schema!(
    THREADS,
    "plot_threads",
    object(json!({
        "threads": array_of(object(json!({
            "name": string(),
            "note": string(),
            "chapters": array_of(object(json!({
                "n": { "type": "integer" },
                "role": { "type": "string", "enum": ["setup", "advance", "payoff"] },
            }))),
        }))),
    }))
);

schema!(
    CONTINUITY,
    "continuity",
    object(json!({
        "facts": strings(),
        "issues": array_of(object(json!({ "quote": string(), "contradicts": string(), "problem": string() }))),
    }))
);

schema!(
    CONTRADICTION,
    "contradiction",
    object(json!({ "sentenceSays": string(), "factSays": string(), "contradiction": { "type": "boolean" } }))
);

schema!(
    COMPATIBLE,
    "compatible",
    object(json!({ "sentenceSays": string(), "factSays": string(), "canBothBeTrue": { "type": "boolean" } }))
);

schema!(CHAPTER_PLAN, "chapter_plan", object(json!({ "summary": string(), "beats": strings() })));

schema!(WHAT_IF, "what_if", object(json!({ "directions": array_of(object(json!({ "title": string(), "what": string() }))) })));

/// Who says each numbered line of dialogue: one of `names`, or "other".
pub fn speakers(names: &[String]) -> Schema {
    let mut who: Vec<&str> = names.iter().map(String::as_str).collect();
    who.push("other");
    Schema {
        name: "speakers",
        schema: object(json!({
            "lines": array_of(object(json!({ "line": { "type": "integer" }, "speaker": { "type": "string", "enum": who } }))),
        })),
    }
}

schema!(VOICE_FIT, "voice_fit", object(json!({ "heard": string(), "soundsLikeThem": { "type": "boolean" } })));

schema!(KIT_PIECE, "kit_piece", object(json!({ "text": string() })));

schema!(VERSIONS, "versions", object(json!({ "versions": strings() })));

schema!(NAMES, "names", object(json!({ "names": strings() })));

// Corrections to a draft: each exact text from it and what goes there instead.
schema!(FIXES, "draft_fixes", object(json!({ "changes": array_of(object(json!({ "find": string(), "replace": string() }))) })));

fn one_of(values: &[&str]) -> Value {
    json!({ "type": "string", "enum": values })
}

fn number() -> Value {
    json!({ "type": "number" })
}

// The model's design for the book's pages, in the order the prompt lists
// the fields. Mapped onto a real design by `design::from_suggestion`.
schema!(
    DESIGN,
    "page_design",
    object(json!({
        "closestPreset": one_of(&design::preset_ids()),
        "trim": one_of(&design::trim_ids()),
        "font": one_of(&design::font_ids()),
        "size": number(),
        "leading": number(),
        "align": one_of(design::ALIGN),
        "indent": number(),
        "spacing": number(),
        "firstLine": one_of(design::FIRST_LINE),
        "openerStyle": one_of(design::OPENER_STYLE),
        "numbering": one_of(design::NUMBERING),
        "ornament": string(),
        "sceneBreak": string(),
        "runningHead": one_of(design::RUNNING_HEAD),
        "folio": one_of(design::FOLIO),
        "margins": object(json!({ "top": number(), "bottom": number(), "inner": number(), "outer": number() })),
        "tint": string(),
        "ink": string(),
        "accent": string(),
        "texture": one_of(design::TEXTURE),
        "rationale": string(),
    }))
);

/// Every schema, for tests and anything that wants to list them.
pub fn all() -> [&'static Schema; 31] {
    [
        &INTERVIEW,
        &OUTLINE,
        &REFINED_OUTLINE,
        &SPREAD_PLAN,
        &BIBLE,
        &VISUAL_BIBLE,
        &SUMMARY,
        &DESIGN,
        &CHAPTER_PLAN,
        &BIBLE_UPDATES,
        &CONTINUITY,
        &CONTRADICTION,
        &COMPATIBLE,
        &WIKI_FACTS,
        &TIDY,
        &WIKI_RELATIONS,
        &POV,
        &THREADS,
        &THREAD_TOUCHES,
        &CRITIQUE,
        &VOICE,
        &REPORT_CHECK,
        &REPORT_READ,
        &WHAT_IF,
        &VOICE_FIT,
        &KIT_PIECE,
        &NAMES,
        &VERSIONS,
        &CHARACTER_FIELDS,
        &PLACE_FIELDS,
        &FIXES,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_that_read_are_named_by_real_schemas() {
        let read: Vec<&str> = all().iter().filter(|s| s.reads()).map(|s| s.name).collect();
        assert_eq!(read.len(), 18, "a name in Schema::reads matches no schema: {read:?}");
        assert!(SUMMARY.reads() && WIKI_FACTS.reads() && CONTINUITY.reads());
        assert!(!OUTLINE.reads() && !NAMES.reads() && !DESIGN.reads(), "what invents stays warm");
    }

    fn validator(s: &Schema) -> jsonschema::Validator {
        jsonschema::validator_for(&s.schema).unwrap_or_else(|e| panic!("{} is not a valid schema: {e}", s.name))
    }

    /// OpenAI's strict mode: every object lists all its properties as
    /// required and forbids others.
    fn assert_strict(v: &Value, at: &str) {
        if v["type"] == "object" {
            let props: Vec<&String> = v["properties"].as_object().unwrap().keys().collect();
            let required: Vec<&str> = v["required"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
            assert_eq!(props.len(), required.len(), "{at}: every property must be required");
            assert_eq!(v["additionalProperties"], false, "{at}: extra properties must be forbidden");
            for (k, p) in v["properties"].as_object().unwrap() {
                assert_strict(p, &format!("{at}.{k}"));
            }
        }
        if v["type"] == "array" {
            assert_strict(&v["items"], &format!("{at}[]"));
        }
    }

    #[test]
    fn every_schema_is_valid_and_strict() {
        for s in all() {
            validator(s);
            assert_strict(&s.schema, s.name);
        }
    }

    #[test]
    fn real_answers_pass() {
        let cases = [
            (
                &*INTERVIEW,
                json!({ "noted": [{ "area": "hero", "fact": "Jo writes plays." }], "readBack": "So Jo writes.", "question": "Who is in her way?", "area": "obstacle", "options": ["Aunt March", "Her temper"] }),
            ),
            (
                &*OUTLINE,
                json!({ "synopsis": "S", "acts": [{ "n": 1, "title": "Cover" }], "chapters": [{ "title": "Playing Pilgrims", "summary": "s", "beats": ["a"], "act": 1 }] }),
            ),
            (
                &*SPREAD_PLAN,
                json!({ "refrain": "Not yet!", "synopsis": "s", "spreads": [{ "n": 1, "title": "t", "text": "x", "art": "y" }] }),
            ),
            (
                &*BIBLE,
                json!({ "characters": [{ "name": "Jo", "role": "protagonist", "description": "d", "arc": "a", "relationships": [{ "with": "Beth", "is": "sister" }] }], "locations": [], "lore": [{ "name": "Ink", "description": "remembers" }], "themes": ["truth"], "styleGuide": "spare" }),
            ),
            (
                &*VISUAL_BIBLE,
                json!({ "style": "watercolour", "palette": ["ochre"], "characters": [{ "name": "Peter", "look": "blue jacket" }] }),
            ),
            (&*SUMMARY, json!({ "summary": "So far." })),
            (
                &*DESIGN,
                json!({
                    "closestPreset": "heirloom", "trim": "5.25x8", "font": "caslon", "size": 11, "leading": 1.48, "align": "justify",
                    "indent": 1.1, "spacing": 0, "firstLine": "smallcaps", "openerStyle": "ornament", "numbering": "roman", "ornament": "❧",
                    "sceneBreak": "❧", "runningHead": "title-chapter", "folio": "bottom-center",
                    "margins": { "top": 0.85, "bottom": 0.95, "inner": 0.9, "outer": 0.7 },
                    "tint": "#efe5cf", "ink": "#2d2418", "accent": "#6b4a2b", "texture": "linen", "rationale": "Quiet and warm."
                }),
            ),
        ];
        for (s, answer) in cases {
            let errors: Vec<String> = validator(s).iter_errors(&answer).map(|e| e.to_string()).collect();
            assert!(errors.is_empty(), "{}: {errors:?}", s.name);
        }
    }

    /// Ollama builds its grammar in property order, so the order written here
    /// is the order the model must answer in: what was settled before
    /// the next question, the question before its area, the synopsis before the acts it organises.
    #[test]
    fn properties_keep_their_written_order() {
        let keys = |s: &Schema| s.schema["properties"].as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        assert_eq!(keys(&INTERVIEW), ["noted", "readBack", "question", "area", "options"]);
        assert_eq!(keys(&OUTLINE), ["synopsis", "acts", "chapters"]);
        assert_eq!(INTERVIEW.schema["required"], json!(["noted", "readBack", "question", "area", "options"]));
    }

    #[test]
    fn wrong_shapes_fail() {
        // An interview area that doesn't exist.
        let turn = |area: &str| json!({ "noted": [], "readBack": "", "question": "q", "area": area, "options": [] });
        assert!(!validator(&INTERVIEW).is_valid(&turn("plot")));
        // A refined outline that misses the author's chapter target.
        let two = json!({ "title": "t", "summary": "s", "beats": [], "act": 1 });
        assert!(!validator(&refined_outline(Some(3))).is_valid(&json!({ "acts": [], "chapters": [two, two] })));
        assert!(validator(&refined_outline(Some(2))).is_valid(&json!({ "acts": [], "chapters": [two, two] })));
        // An area that's already settled.
        assert!(!validator(&interview(&["hero", "place"], &["place"])).is_valid(&turn("hero")));
        // A missing field.
        assert!(!validator(&SUMMARY).is_valid(&json!({})));
        // A chapter as a bare string, the way small models often drift.
        assert!(!validator(&OUTLINE).is_valid(&json!({ "synopsis": "s", "acts": [], "chapters": ["Playing Pilgrims"] })));
        // A made-up role.
        assert!(!validator(&BIBLE).is_valid(
            &json!({ "characters": [{ "name": "M", "role": "villain", "description": "", "arc": "" }], "locations": [], "themes": [], "styleGuide": "" })
        ));
    }
}
