//! A model's report card: three short tests of what Sagaloom asks of a
//! model, graded without a model. Checking (a yes/no question about one
//! sentence) runs first, so the model is loaded before writing is timed;
//! reading pulls people and places from a passage as JSON; writing
//! continues a passage in past tense.

use crate::model::message::Message;
use serde_json::{Value, json};

use crate::model::answers::{NamedFact, ReportRead};
use crate::model::prompts::Messages;

pub const PASSAGE: &str = "Jo climbed the last of the garret stairs with the candle in her fist. Below, the house lay dark and still. \
Her friend Laurie had walked out to Plumfield at dusk, the way he always did when the club sent for him, and he had not come back. \
She set the candle on the sill, pulled her shawl close, and waited for the gate to creak.";

/// The fact and sentences of the checking test: the first contradicts it.
pub const FACT: &str = "The garret stove never goes out, not even in the hardest winter.";
pub const CHECKS: [(&str, bool); 2] = [
    ("By dawn the garret stove had gone cold, and frost had grown across the window.", true),
    ("The garret was dark and still under the low eaves.", false),
];

pub fn checking_messages(sentence: &str) -> Messages {
    vec![
        Message::system("You check a novel for continuity errors. Respond with JSON only."),
        Message::user(format!(
            "FACT from the story bible: {FACT}\nSENTENCE from the novel: \"{sentence}\"\n\nDoes the sentence contradict the fact? Return JSON: {{\"contradiction\":true}} or {{\"contradiction\":false}}"
        )),
    ]
}

pub fn reading_messages() -> Messages {
    vec![
        Message::system("You read fiction for a story bible. Respond with JSON only."),
        Message::user(format!(
            "PASSAGE:\n{PASSAGE}\n\nList every named person and every named place in the passage, each with one fact the passage gives about them. Name only what the passage names.\n\nReturn JSON: {{\"people\":[{{\"name\":\"...\",\"fact\":\"...\"}}],\"places\":[{{\"name\":\"...\",\"fact\":\"...\"}}]}}"
        )),
    ]
}

pub fn writing_messages() -> Messages {
    vec![
        Message::system(
            "You are a novelist. Continue the passage in the same voice: third person, past tense. Write only the prose, about 120 words. No preamble, no notes, no headings.",
        ),
        Message::user(format!("{PASSAGE}\n\nContinue from here.")),
    ]
}

/// One test's result.
pub fn grade(ok: bool, note: impl Into<String>) -> Value {
    json!({ "ok": ok, "note": note.into() })
}

/// Checking passes when both answers are right.
pub fn grade_checking(answers: &[Option<bool>]) -> Value {
    let right = CHECKS.iter().zip(answers).filter(|((_, want), got)| **got == Some(*want)).count();
    match right {
        2 => grade(true, "Caught the contradiction and let the harmless sentence be."),
        _ if answers.contains(&None) => grade(false, "Didn't answer in the JSON asked for."),
        _ if answers.first() != Some(&Some(true)) => grade(false, "Missed a plain contradiction."),
        _ => grade(false, "Flagged a sentence that contradicts nothing."),
    }
}

/// Reading passes when it finds Laurie and Plumfield and names nobody
/// and nowhere the passage doesn't.
pub fn grade_reading(d: &ReportRead) -> Value {
    let names = |list: &[NamedFact]| list.iter().map(|e| e.name.trim().to_string()).filter(|n| !n.is_empty()).collect::<Vec<_>>();
    let (people, places) = (names(&d.people), names(&d.places));
    if people.is_empty() && places.is_empty() {
        return grade(false, "Didn't answer in the JSON asked for.");
    }
    let lower = PASSAGE.to_lowercase();
    let invented: Vec<&String> = people.iter().chain(&places).filter(|n| !lower.contains(&n.to_lowercase())).collect();
    let has = |list: &[String], want: &str| list.iter().any(|n| n.to_lowercase().contains(want));
    let mut missed = Vec::new();
    if !has(&people, "laurie") {
        missed.push("Laurie");
    }
    if !has(&places, "plumfield") {
        missed.push("Plumfield");
    }
    match (missed.is_empty(), invented.is_empty()) {
        (true, true) => grade(true, "Found the people and places, and invented none."),
        (_, false) => grade(
            false,
            format!("Named things the passage doesn't: {}.", invented.iter().map(|n| n.as_str()).collect::<Vec<_>>().join(", ")),
        ),
        _ => grade(false, format!("Missed {}.", missed.join(" and "))),
    }
}

/// Writing passes with enough prose, no chatter around it, and past tense.
pub fn grade_writing(text: &str, seconds: f64) -> Value {
    let words = text.split_whitespace().count();
    let rate = if seconds > 0.0 { words as f64 / seconds } else { 0.0 };
    let speed = format!("{words} words at {rate:.0} words a second");
    let start = text.trim_start().to_lowercase();
    let chatter = ["here is", "here's", "sure", "certainly", "continuing", "of course", "```", "# "].iter().any(|p| start.starts_with(p));
    // Narration outside quotes: present-tense verbs against past ones.
    let mut narration = String::new();
    let mut open = false;
    for c in text.chars() {
        match c {
            '“' => open = true,
            '”' => open = false,
            '"' => open = !open,
            _ if !open => narration.push(c),
            _ => {}
        }
    }
    let n = format!(" {} ", narration.to_lowercase().replace(|c: char| !c.is_alphanumeric() && c != '\'', " "));
    let count = |ws: &[&str]| ws.iter().map(|w| n.matches(&format!(" {w} ")).count()).sum::<usize>();
    let present = count(&["is", "are", "am", "climbs", "waits", "stands", "looks", "says", "walks", "turns"]);
    let past = count(&["was", "were", "had", "climbed", "waited", "stood", "looked", "said", "walked", "turned"]);
    let mut out = if words < 60 {
        grade(false, format!("Only {words} words."))
    } else if chatter {
        grade(false, "Talked about the prose instead of only writing it.")
    } else if present > past {
        grade(false, "Slipped into present tense.")
    } else {
        grade(true, format!("Kept the voice and tense: {speed}."))
    };
    out["wordsPerSecond"] = json!((rate * 10.0).round() / 10.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checking_needs_both_answers_right() {
        assert_eq!(grade_checking(&[Some(true), Some(false)])["ok"], true);
        assert_eq!(grade_checking(&[Some(false), Some(false)])["note"], "Missed a plain contradiction.");
        assert_eq!(grade_checking(&[Some(true), Some(true)])["note"], "Flagged a sentence that contradicts nothing.");
        assert_eq!(grade_checking(&[None, Some(false)])["note"], "Didn't answer in the JSON asked for.");
    }

    #[test]
    fn reading_finds_what_is_there_and_nothing_else() {
        let ok =
            json!({ "people": [{ "name": "Jo" }, { "name": "Laurie" }], "places": [{ "name": "Plumfield" }, { "name": "the garret" }] });
        let read = |v: Value| crate::model::answers::read::<ReportRead>(&v.to_string()).unwrap();
        assert_eq!(grade_reading(&read(ok))["ok"], true);
        let invented = json!({ "people": [{ "name": "Laurie" }, { "name": "Beth" }], "places": [{ "name": "Plumfield" }] });
        assert_eq!(grade_reading(&read(invented))["note"], "Named things the passage doesn't: Beth.");
        assert_eq!(grade_reading(&read(json!({ "people": [{ "name": "Jo" }], "places": [] })))["note"], "Missed Laurie and Plumfield.");
        assert_eq!(grade_reading(&ReportRead::default())["ok"], false);
    }

    #[test]
    fn writing_is_long_enough_plain_and_past_tense() {
        let past =
            "The wick took at last. She watched the flame climb and steady, and she turned to the window. \"Where are you?\" she said. "
                .repeat(4);
        let g = grade_writing(&past, 4.0);
        assert_eq!(g["ok"], true, "{g}");
        assert!(g["note"].as_str().unwrap().contains("words at"));
        assert_eq!(grade_writing("Too short.", 1.0)["note"], "Only 2 words.");
        assert_eq!(
            grade_writing(&format!("Here is the continuation:\n\n{past}"), 4.0)["note"],
            "Talked about the prose instead of only writing it."
        );
        let present = "The wick takes at last. She is at the window and she turns. The sea is black and the boats are gone. ".repeat(5);
        assert_eq!(grade_writing(&present, 4.0)["note"], "Slipped into present tense.");
    }
}
