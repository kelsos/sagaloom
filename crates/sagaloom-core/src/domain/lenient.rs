//! Field readers for book files written by hand or by older builds. A field
//! of the wrong type reads as its empty value instead of failing the whole
//! document.

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Number, Value};

use crate::json::to_num;

/// A string; numbers and booleans as written, anything else empty.
pub fn string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s,
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    })
}

/// The strings of an array; numbers and booleans as written, others skipped.
pub fn strings<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Array(items) => items
            .into_iter()
            .filter_map(|v| match v {
                Value::String(s) => Some(s),
                Value::Number(n) => Some(n.to_string()),
                Value::Bool(b) => Some(b.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    })
}

/// The items of an array that read as `T`; the others are skipped.
pub fn items<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Array(items) => items.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect(),
        _ => Vec::new(),
    })
}

/// A number as written; anything JS's `+x` reads as one is coerced, kept
/// integral when it can be. Missing or unreadable is 0.
pub fn number<'de, D: Deserializer<'de>>(d: D) -> Result<Number, D::Error> {
    Ok(coerce(&Value::deserialize(d)?).unwrap_or_else(|| Number::from(0)))
}

/// Like [`number`], but missing, null or unreadable stays `None`.
pub fn some_number<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Number>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Null => None,
        v => coerce(&v),
    })
}

/// Only a real number; anything else is `None`. For positions, where a
/// coerced 0 would move the card.
pub fn only_number<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Number>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => Some(n),
        _ => None,
    })
}

fn coerce(v: &Value) -> Option<Number> {
    if let Value::Number(n) = v {
        return Some(n.clone());
    }
    let n = to_num(Some(v))?;
    Some(if n.fract() == 0.0 && n.abs() < 9.0e15 { Number::from(n as i64) } else { Number::from_f64(n)? })
}

/// True only when written as `true`.
pub fn flag<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(Value::deserialize(d)? == Value::Bool(true))
}

/// An object as written; anything else is empty.
pub fn object<'de, D: Deserializer<'de>>(d: D) -> Result<Map<String, Value>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Object(m) => m,
        _ => Map::new(),
    })
}

/// A count or a 1-based position as the model wrote it; anything that isn't
/// a whole number of at least zero is `None`.
pub fn count<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    Ok(coerce(&Value::deserialize(d)?).and_then(|n| n.as_f64()).filter(|n| *n >= 0.0 && n.fract() == 0.0).map(|n| n as u64))
}

/// A real number as written; anything else is `None`.
pub fn some_f64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Null => None,
        v => coerce(&v).and_then(|n| n.as_f64()),
    })
}

/// A nested object that reads as `T`, or `T`'s default.
pub fn or_default<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).unwrap_or_default())
}

/// A yes or no as written; anything else is `None`.
pub fn some_bool<'de, D: Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
    Ok(Value::deserialize(d)?.as_bool())
}
