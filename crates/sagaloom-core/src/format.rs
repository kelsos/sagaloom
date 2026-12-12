//! The on-disk book format and how it evolves.
//!
//! Version 0 is a book from before there was a version marker. Books now
//! carry a `formatVersion` field in book.json, and an older book is migrated
//! forward the first time this build touches it.
//!
//! Rules for changing the format:
//! - Only ever add fields or files. Never rename or repurpose an existing one.
//! - Bump [`CURRENT`] and add an `if version < N` step to `Store::migrate`.
//!   Every book access goes through `Store::begin` (or `Store::meta`), which
//!   runs it, so no other code needs to know about versions.

use serde_json::{Value, json};

/// The format version this build writes.
pub const CURRENT: u64 = 1;

pub fn version_of(meta: &Value) -> u64 {
    meta.get("formatVersion").and_then(Value::as_u64).unwrap_or(0)
}

/// Defaults for every book.json field older books may lack. New books and
/// migrated books both get them from here.
fn meta_defaults() -> Value {
    json!({
        "title": "Untitled", "author": "", "genre": "", "premise": "", "synopsis": "",
        "pov": "Third person limited", "tense": "Past", "kind": "novel",
        "ageBand": "picture", "wordTarget": 0,
    })
}

/// Fill missing or null fields from [`meta_defaults`]; empty strings count as
/// missing for the fields that must never be blank.
pub fn apply_meta_defaults(meta: &mut Value) {
    let Some(m) = meta.as_object_mut() else { return };
    for (k, v) in meta_defaults().as_object().unwrap() {
        let blank = matches!(m.get(k), None | Some(Value::Null))
            || (matches!(k.as_str(), "title" | "pov" | "tense" | "kind" | "ageBand") && m.get(k) == Some(&json!("")));
        if blank {
            m.insert(k.clone(), v.clone());
        }
    }
    if m.get("kind") != Some(&json!("picture")) {
        m.insert("kind".into(), json!("novel"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_fill_gaps_only() {
        let mut m = json!({ "title": "", "pov": "First", "kind": "weird" });
        apply_meta_defaults(&mut m);
        assert_eq!(m["title"], "Untitled");
        assert_eq!(m["pov"], "First");
        assert_eq!(m["kind"], "novel");
        assert_eq!(m["tense"], "Past");
    }
}
