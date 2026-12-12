//! Small helpers for reading loosely-shaped JSON: a missing or mistyped
//! value reads as empty.

use serde_json::Value;

/// Find the first JSON object or array in a model's answer, skipping any
/// prose or code fences a small model wraps around it, and trimming
/// [spills](trim_spills) out of its strings.
pub fn parse_loose(text: &str) -> Option<Value> {
    let mut v = find_json(text)?;
    trim_spills(&mut v);
    Some(v)
}

fn find_json(text: &str) -> Option<Value> {
    if text.trim().is_empty() {
        return None;
    }
    if let Ok(v) = serde_json::from_str(text) {
        return Some(v);
    }
    let cleaned = text.replace("```json", "").replace("```JSON", "").replace("```", "");
    let start = cleaned.find(['{', '['])?;
    let open = cleaned.as_bytes()[start];
    let close = if open == b'{' { b'}' } else { b']' };
    let mut depth = 0i32;
    for (i, b) in cleaned.bytes().enumerate().skip(start) {
        if b == open {
            depth += 1;
        } else if b == close {
            depth -= 1;
            if depth == 0 {
                return serde_json::from_str(&cleaned[start..=i]).ok();
            }
        }
    }
    None
}

/// Under a grammar, a model that closes a string with a typographic quote
/// (`”`) hasn't closed it, so the JSON it meant to write next lands in the
/// value: `"The Storm”}]}, {"`. Cut each string at a quote followed by a
/// closing bracket, which real titles and prose don't contain.
fn trim_spills(v: &mut Value) {
    match v {
        Value::String(s) => {
            let cut = s.char_indices().find_map(|(i, c)| {
                let rest = s[i + c.len_utf8()..].trim_start();
                (matches!(c, '"' | '\u{201c}' | '\u{201d}') && rest.starts_with(['}', ']'])).then_some(i)
            });
            if let Some(i) = cut {
                s.truncate(s[..i].trim_end().len());
            }
        }
        Value::Array(items) => items.iter_mut().for_each(trim_spills),
        Value::Object(map) => map.values_mut().for_each(trim_spills),
        _ => {}
    }
}

/// String value of `v[key]`, or "" when missing / not a scalar. Numbers and
/// booleans are stringified because JS template literals would do the same.
pub fn s(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

/// `v[key] || default`: the string, unless it's missing or empty.
pub fn str_or(v: &Value, key: &str, default: &str) -> String {
    or(&s(v, key), default).to_string()
}

/// `value || default` for strings.
pub fn or<'a>(value: &'a str, default: &'a str) -> &'a str {
    if value.is_empty() { default } else { value }
}

pub fn arr(v: &Value, key: &str) -> Vec<Value> {
    v.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

/// Borrowing version of [`arr`] for read-only walks over large arrays.
pub fn arr_ref<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

/// JS-style `+x` for a field: numbers, numeric strings, booleans and null all
/// coerce; anything non-finite is None.
pub fn num(v: &Value, key: &str) -> Option<f64> {
    to_num(v.get(key))
}

pub fn to_num(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        Value::Null => Some(0.0),
        _ => None,
    }
    .filter(|f| f.is_finite())
}

/// Strings of an array field, skipping non-strings.
pub fn strings(v: &Value, key: &str) -> Vec<String> {
    arr_ref(v, key).iter().filter_map(|x| x.as_str().map(String::from)).collect()
}

/// Overlay `extra`'s keys onto a copy of `base` (one level deep).
pub fn overlay(base: &Value, extra: Option<&Value>) -> Value {
    let mut out = base.clone();
    if let (Some(o), Some(e)) = (out.as_object_mut(), extra.and_then(Value::as_object)) {
        o.extend(e.clone());
    }
    out
}

/// `${name}` substitution for prompt templates, so a template reads as the
/// prompt it produces.
pub fn tpl(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("${{{k}}}"), v);
    }
    out
}

/// Truncate to at most `n` chars (not bytes).
pub fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn loose_parse_handles_fences_and_prose() {
        let v = parse_loose("Sure! ```json\n{\"a\": [1, {\"b\": 2}]}\n``` hope that helps").unwrap();
        assert_eq!(v["a"][1]["b"], 2);
        assert!(parse_loose("no json here").is_none());
        assert_eq!(parse_loose("[1,2]").unwrap()[1], 2);
    }

    #[test]
    fn loose_parse_trims_spilled_json() {
        let v = parse_loose(r#"{"acts":[{"title":"The Gauntlet \u2013 Laurie\u2019s Pressure\u201d}]} ,{"},{"title":"Dawn\u201d}]}\uff0c\u201cchapters\u201d:[{"}]}"#).unwrap();
        assert_eq!(v["acts"][0]["title"], "The Gauntlet \u{2013} Laurie\u{2019}s Pressure");
        assert_eq!(v["acts"][1]["title"], "Dawn");
        let kept = json!({ "title": "The \u{201c}Ghost\u{201d}", "summary": "She said \"go\" [twice]." });
        assert_eq!(parse_loose(&kept.to_string()).unwrap(), kept);
    }

    #[test]
    fn tpl_substitutes() {
        assert_eq!(tpl("a ${x} b ${x}", &[("x", "1")]), "a 1 b 1");
    }

    #[test]
    fn coercion_and_overlay() {
        assert_eq!(num(&json!({ "a": " 2.5 " }), "a"), Some(2.5));
        assert_eq!(str_or(&json!({ "a": "" }), "a", "d"), "d");
        assert_eq!(overlay(&json!({ "a": 1, "b": 2 }), Some(&json!({ "b": 3 }))), json!({ "a": 1, "b": 3 }));
    }
}
