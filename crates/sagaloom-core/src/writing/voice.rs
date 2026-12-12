//! The author's voice, measured from their own chapters: sentence length
//! and variety, paragraphs, how much is dialogue, contractions, adverbs and
//! the words they lean on. The numbers ground the model's description of
//! the voice (a style guide), and excerpts show it.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::plan::bible::sentences;

/// Too little text says nothing reliable about a voice.
pub const MIN_WORDS: usize = 500;

/// Common words that say nothing about a voice.
const COMMON: &[&str] = &[
    "the",
    "and",
    "a",
    "an",
    "of",
    "to",
    "in",
    "on",
    "at",
    "for",
    "with",
    "from",
    "by",
    "as",
    "it",
    "its",
    "it's",
    "is",
    "was",
    "were",
    "be",
    "been",
    "are",
    "am",
    "i",
    "you",
    "he",
    "she",
    "we",
    "they",
    "me",
    "him",
    "her",
    "us",
    "them",
    "my",
    "your",
    "his",
    "our",
    "their",
    "that",
    "this",
    "these",
    "those",
    "there",
    "then",
    "than",
    "but",
    "or",
    "not",
    "no",
    "so",
    "if",
    "had",
    "has",
    "have",
    "do",
    "did",
    "does",
    "said",
    "what",
    "when",
    "where",
    "who",
    "which",
    "how",
    "all",
    "out",
    "up",
    "down",
    "into",
    "over",
    "one",
    "would",
    "could",
    "should",
    "will",
    "can",
    "just",
    "like",
    "back",
    "about",
    "her",
    "now",
    "again",
    "still",
    "only",
    "too",
    "very",
    "more",
    "some",
    "any",
    "own",
    "off",
    "through",
    "after",
    "before",
    "while",
    "because",
    "around",
    "away",
    "here",
    "know",
    "see",
    "go",
    "get",
    "got",
    "come",
    "came",
    "went",
    "looked",
    "look",
    "say",
    "says",
    "time",
    "way",
    "even",
    "something",
    "nothing",
    "don't",
    "didn't",
    "i'm",
    "she'd",
    "he'd",
    "we'd",
    "they'd",
];

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’'))
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase().replace('’', "'"))
        .collect()
}

/// What the numbers say about the voice. `texts` are chapters' prose.
pub fn measure(texts: &[String]) -> Value {
    let all = texts.join("\n\n");
    let ws = words(&all);
    let n = ws.len().max(1) as f64;
    let lens: Vec<f64> = sentences(&all).iter().map(|s| words(s).len() as f64).filter(|l| *l > 0.0).collect();
    let mean = lens.iter().sum::<f64>() / lens.len().max(1) as f64;
    let spread = (lens.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / lens.len().max(1) as f64).sqrt();
    let short = lens.iter().filter(|l| **l <= 6.0).count() as f64 / lens.len().max(1) as f64;
    let long = lens.iter().filter(|l| **l >= 30.0).count() as f64 / lens.len().max(1) as f64;
    let paragraphs: Vec<&str> = all.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).collect();
    let per_paragraph = lens.len() as f64 / paragraphs.len().max(1) as f64;
    // Dialogue: characters inside quotation marks, straight or curly.
    let (mut inside, mut quoted, mut open) = (0usize, 0usize, false);
    for c in all.chars() {
        match c {
            '“' => open = true,
            '”' => open = false,
            '"' => open = !open,
            _ if open => quoted += 1,
            _ => {}
        }
        inside += 1;
    }
    let contractions = ws.iter().filter(|w| w.contains('\'') && !w.ends_with("'s")).count();
    let adverbs = ws
        .iter()
        .filter(|w| {
            w.len() > 4
                && w.ends_with("ly")
                && !["only", "early", "family", "holy", "ugly", "reply", "lonely", "silly"].contains(&w.as_str())
        })
        .count();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for w in &ws {
        if w.len() > 3 && !COMMON.contains(&w.as_str()) && !w.chars().any(|c| c.is_ascii_digit()) {
            *counts.entry(w).or_insert(0) += 1;
        }
    }
    // Names are the story's, not the voice's: leave out words mostly capitalised in the text.
    let capitalised = |w: &str, count: usize| all.matches(&capitalise(w)).count() * 2 > count;
    let mut favourites: Vec<(&str, usize)> = counts.into_iter().filter(|(w, c)| *c >= 3 && !capitalised(w, *c)).collect();
    favourites.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let per_thousand = |k: usize| (k as f64 * 1000.0 / n).round();
    json!({
        "words": ws.len(),
        "sentenceWords": (mean * 10.0).round() / 10.0,
        "sentenceSpread": (spread * 10.0).round() / 10.0,
        "shortSentences": (short * 100.0).round(),
        "longSentences": (long * 100.0).round(),
        "sentencesPerParagraph": (per_paragraph * 10.0).round() / 10.0,
        "dialogue": (quoted as f64 * 100.0 / inside.max(1) as f64).round(),
        "contractionsPerThousand": per_thousand(contractions),
        "adverbsPerThousand": per_thousand(adverbs),
        "favourites": favourites.iter().take(12).map(|(w, _)| *w).collect::<Vec<_>>(),
    })
}

fn capitalise(w: &str) -> String {
    let mut c = w.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The numbers as plain sentences, for the model and the author.
pub fn describe(m: &Value) -> Vec<String> {
    let f = |k: &str| m[k].as_f64().unwrap_or(0.0);
    let mut out = vec![
        format!(
            "Sentences average {} words (most fall within {} words of that); {}% are six words or fewer and {}% are thirty or more.",
            f("sentenceWords"),
            f("sentenceSpread"),
            f("shortSentences"),
            f("longSentences")
        ),
        format!("Paragraphs average {} sentences.", f("sentencesPerParagraph")),
        format!("About {}% of the text is dialogue.", f("dialogue")),
        format!("{} contractions and {} -ly adverbs per thousand words.", f("contractionsPerThousand"), f("adverbsPerThousand")),
    ];
    let favourites: Vec<&str> = m["favourites"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !favourites.is_empty() {
        out.push(format!("Words the author returns to: {}.", favourites.join(", ")));
    }
    out
}

/// Passages that show the voice: from up to three chapters spread through
/// the book, each about `size` words from a paragraph a quarter of the way in.
pub fn excerpts(texts: &[String], size: usize) -> Vec<String> {
    let written: Vec<&String> = texts.iter().filter(|t| words(t).len() >= 60).collect();
    let picks: Vec<&String> = match written.len() {
        0 => vec![],
        1 | 2 => written.clone(),
        n => vec![written[0], written[n / 2], written[n - 1]],
    };
    picks
        .into_iter()
        .map(|t| {
            let paragraphs: Vec<&str> = t.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).collect();
            let mut out = Vec::new();
            let mut count = 0;
            for p in paragraphs.iter().skip(paragraphs.len() / 4) {
                out.push(*p);
                count += words(p).len();
                if count >= size {
                    break;
                }
            }
            out.join("\n\n")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_of_a_voice() {
        let text = "Jo ran. She didn't stop. The garret, cold and grey and older than the club that ruled it, waited for her.\n\n\
                    “Where?” Beth asked. “Where's the pen?”\n\nJo said nothing. The garret waited. The garret always waited, quietly."
            .to_string();
        let m = measure(&[text]);
        assert_eq!(m["words"], 38);
        assert_eq!(m["dialogue"], 10.0, "{m}");
        assert_eq!((m["sentenceWords"].as_f64(), m["shortSentences"].as_f64()), (Some(4.2), Some(89.0)));
        assert_eq!(m["contractionsPerThousand"], 26.0, "didn't; a word ending in 's may be a possessive, so where's isn't counted");
        assert_eq!(m["adverbsPerThousand"], 26.0, "quietly");
        assert_eq!(m["favourites"], json!(["garret", "waited"]), "Jo is a name: mostly capitalised");
        assert!(describe(&m)[2].contains("% of the text is dialogue"));
    }

    #[test]
    fn excerpts_come_from_across_the_book() {
        let ch = |w: &str| (0..8).map(|i| format!("{w} {i} {}", "word ".repeat(20))).collect::<Vec<_>>().join("\n\n");
        let texts = vec![ch("first"), ch("second"), ch("third"), ch("fourth"), "too short".to_string()];
        let picked = excerpts(&texts, 40);
        assert_eq!(picked.len(), 3);
        assert!(picked[0].starts_with("first 2") && picked[1].starts_with("third 2") && picked[2].starts_with("fourth 2"), "{picked:?}");
        assert_eq!(picked[0].split("\n\n").count(), 2, "about 40 words each");
    }
}
