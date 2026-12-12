//! Cutting a model's streamed answer down to what was asked for. Small
//! models asked to rewrite or revise one paragraph often keep going: an
//! explanation of the change after a blank line, or sentences of their own
//! inside the paragraph. The stream ends where the answer should, which
//! also stops the model.

use std::sync::LazyLock;

use bytes::Bytes;
use futures::StreamExt;
use futures::stream::BoxStream;
use serde_json::{Value, json};

use crate::{Result, model::providers};

/// Where the first paragraph of `seen` + `piece` ends, as a byte offset into
/// `piece`: the first blank line after the text has begun. `None` while the
/// paragraph is still going. An offset of 0 means the break began in `seen`.
/// A paragraph ending in a colon is a lead-in ("Here is the revision:"),
/// not the answer, so the one after it counts instead.
pub fn paragraph_end(seen: &str, piece: &str) -> Option<usize> {
    let all = format!("{seen}{piece}");
    let begun = all.find(|c: char| !c.is_whitespace())?;
    let bytes = all.as_bytes();
    let mut i = begun;
    while let Some(n) = all[i..].find('\n') {
        let at = i + n;
        let mut j = at + 1;
        while j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'\r') {
            j += 1;
        }
        if j < bytes.len() && bytes[j] == b'\n' && !all[begun..at].trim_end().ends_with(':') {
            return Some(at.saturating_sub(seen.len()));
        }
        i = at + 1;
    }
    None
}

/// Where the first sentence of `seen` + `piece` to end at or past `words`
/// words ends, as a byte offset into `piece` (0 when it ended in `seen`).
/// A mark counts once what follows it is known to be a space, so a mark at
/// the very end of `piece` waits for the next one.
pub fn sentence_end(seen: &str, piece: &str, words: usize) -> Option<usize> {
    let all = format!("{seen}{piece}");
    let mut count = 0;
    let mut in_word = false;
    let mut chars = all.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c.is_whitespace() {
            in_word = false;
            continue;
        }
        if !in_word {
            in_word = true;
            count += 1;
        }
        if !matches!(c, '.' | '!' | '?') || count < words {
            continue;
        }
        let mut end = i + c.len_utf8();
        while let Some(&(j, q)) = chars.peek() {
            if !matches!(q, '"' | '”' | '’' | '\'' | ')' | '.' | '!' | '?') {
                break;
            }
            end = j + q.len_utf8();
            chars.next();
        }
        if chars.peek().is_some_and(|(_, n)| n.is_whitespace()) {
            return Some(end.saturating_sub(seen.len()));
        }
    }
    None
}

/// A rewrite or revision of a passage with no paragraph break is one
/// paragraph. Small models often carry on past it after a blank line,
/// explaining what they changed or going on with the story, so the stream
/// ends at that blank line with a closing `done` line. Given `words`, it
/// also ends at the first sentence end past that many words: a revision
/// that has said what the passage said and keeps going is adding its own.
/// Dropping the rest of the stream closes the connection, which stops the
/// model too.
pub fn first_paragraph(inner: BoxStream<'static, Result<Bytes>>, words: Option<usize>) -> BoxStream<'static, Result<Bytes>> {
    struct Follow {
        inner: BoxStream<'static, Result<Bytes>>,
        lines: crate::model::lines::LineBuffer,
        seen: String,
        over: bool,
    }
    let start = Follow { inner, lines: Default::default(), seen: String::new(), over: false };
    futures::stream::unfold(start, move |mut f| async move {
        if f.over {
            return None;
        }
        loop {
            let chunk = match f.inner.next().await {
                Some(Ok(chunk)) => chunk,
                Some(Err(e)) => {
                    f.over = true;
                    return Some((Err(e), f));
                }
                None => {
                    f.over = true;
                    return f.lines.finish().map(|l| (Ok(Bytes::from(format!("{l}\n"))), f));
                }
            };
            let mut out = Vec::new();
            for line in f.lines.push(&chunk) {
                let Ok(mut v) = serde_json::from_str::<Value>(&line) else {
                    out.extend_from_slice(line.as_bytes());
                    out.push(b'\n');
                    continue;
                };
                let piece = v["message"]["content"].as_str().unwrap_or("").to_string();
                let sentence = words.and_then(|n| sentence_end(&f.seen, &piece, n));
                if let Some(end) = [paragraph_end(&f.seen, &piece), sentence].into_iter().flatten().min() {
                    v["message"]["content"] = json!(piece[..end].trim_end());
                    out.extend_from_slice(&providers::ndjson(v));
                    out.extend_from_slice(&providers::ndjson(
                        json!({ "message": { "role": "assistant", "content": "" }, "done": true, "done_reason": "stop" }),
                    ));
                    f.over = true;
                    return Some((Ok(Bytes::from(out)), f));
                }
                f.seen.push_str(&piece);
                out.extend_from_slice(&providers::ndjson(v));
            }
            if !out.is_empty() {
                return Some((Ok(Bytes::from(out)), f));
            }
        }
    })
    .boxed()
}

/// Notes that ask a revision to be longer than its passage.
pub static ASKS_FOR_MORE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)\b(?:more|longer|expand|extend|add|adds|adding|elaborate|develop|flesh|lengthen|build out|another sentence)\b")
        .unwrap()
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paragraph_ends_at_the_first_blank_line_after_its_text() {
        assert_eq!(paragraph_end("", "They sat in silence."), None);
        assert_eq!(paragraph_end("", "They sat.\n\nThe revised passage"), Some(9));
        assert_eq!(paragraph_end("", "\n\nThey sat."), None, "blank lines before the text don't end it");
        assert_eq!(paragraph_end("They sat.\n", "\nThe revised"), Some(0), "a break split across pieces");
        assert_eq!(paragraph_end("They sat.", " \n  \nMore"), Some(1), "spaces on the blank line");
        assert_eq!(paragraph_end("", "One line\nand the next."), None, "a single line break isn't a paragraph");
        assert_eq!(paragraph_end("", "Here it is:\n\nThey sat.\n\nI changed"), Some(22), "a lead-in isn't the paragraph");
    }

    #[test]
    fn a_sentence_ends_once_enough_words_are_said() {
        let said = "They sat without exchanging words, the old chair creaking. Jo watched a gull.";
        assert_eq!(sentence_end("", said, 8), Some(58), "past eight words, the first sentence end");
        assert_eq!(sentence_end("", said, 12), None, "the last mark waits to see what follows");
        assert_eq!(sentence_end(said, " More", 12), Some(0));
        let quoted = "“Go,” she said. “Now.” Then";
        assert_eq!(&quoted[..sentence_end("", quoted, 2).unwrap()], "“Go,” she said.");
        assert_eq!(&quoted[..sentence_end("", quoted, 4).unwrap()], "“Go,” she said. “Now.”", "a closing quote goes with it");
        assert_eq!(sentence_end("", "They sat in silence.", 3), None);
        assert!(ASKS_FOR_MORE.is_match("Say more about the lamp.") && ASKS_FOR_MORE.is_match("Expand this"));
        assert!(!ASKS_FOR_MORE.is_match("Change only that; keep the rest of the sentence as it is."));
    }

    #[tokio::test]
    async fn a_revision_stops_at_the_sentence_end_past_its_length() {
        let chunk = |c: &str| Ok(providers::ndjson(json!({ "message": { "role": "assistant", "content": c }, "done": false })));
        let inner = futures::stream::iter(vec![
            chunk("They sat without exchanging words, the creak"),
            chunk(" of the chair the only sound."),
            chunk(" Jo watched a gull circle overhead."),
        ])
        .boxed();
        let out: Vec<u8> = first_paragraph(inner, Some(13)).map(|b| b.unwrap().to_vec()).concat().await;
        let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        let text: String = lines.iter().map(|l| l["message"]["content"].as_str().unwrap_or("")).collect();
        assert_eq!(text, "They sat without exchanging words, the creak of the chair the only sound.");
        assert_eq!(lines.last().unwrap()["done"], true);
    }

    #[tokio::test]
    async fn a_one_paragraph_answer_stops_at_the_blank_line() {
        let chunk = |c: &str| Ok(providers::ndjson(json!({ "message": { "role": "assistant", "content": c }, "done": false })));
        let inner = futures::stream::iter(vec![
            chunk("They sat in"),
            chunk(" silence.\n"),
            chunk("\nThe revised passage replaces"),
            chunk(" only what was between"),
        ])
        .boxed();
        let out: Vec<u8> = first_paragraph(inner, None).map(|b| b.unwrap().to_vec()).concat().await;
        let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        let text: String = lines.iter().map(|l| l["message"]["content"].as_str().unwrap_or("")).collect();
        assert_eq!(text.trim(), "They sat in silence.");
        assert_eq!(lines.last().unwrap()["done"], true, "ends with a done line");
        assert!(!text.contains("revised"));
    }
}
