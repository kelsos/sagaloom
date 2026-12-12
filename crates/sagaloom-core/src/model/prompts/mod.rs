//! Prompt builders: Plan mode (interview, outline, bible), picture-book
//! planning, page design, the running summary, and the reading and checking
//! calls. Each puts the material first in labelled sections and the task
//! last, with the JSON it wants shown once, as small local models follow
//! that best.

use crate::domain::Meta;
use serde_json::Value;

use crate::domain::{Bible, Chapter, Outline, Thread};
use crate::json::{arr, arr_ref, clip, or, s, tpl};
use crate::kinds::Kind;
use crate::plan::interview::{self, Area};
use crate::writing::context;

mod bible;
mod checks;
mod kit;
mod memory;
mod plan;

pub use bible::*;
pub use checks::*;
pub use kit::*;
pub use memory::*;
pub use plan::*;

pub(crate) use crate::model::message::{Message, Messages};

/// An interview question and the author's answer to it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Answer {
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub answer: String,
}

/// What the planning prompts are told about the story: the book's details,
/// the interview and the agreed brief, and what a request adds (the outline
/// being refined, the author's notes, the characters named so far).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StoryContext {
    pub premise: String,
    pub genre: String,
    pub pov: String,
    pub tense: String,
    pub synopsis: String,
    /// The interview as plan.json keeps it, each question with the area it probes.
    pub transcript: Vec<Value>,
    /// Each question the author answered, with the answer.
    pub answers: Vec<Answer>,
    /// What the interview settled, area by area, as its notes say, with any
    /// answer from before notes as Q and A. Empty when nothing was noted.
    pub settled: String,
    /// The story brief the author agreed, if any.
    pub brief: String,
    /// For a picture book: its age band's label, spreads and words on each.
    pub age_label: Option<String>,
    pub spreads: Option<u32>,
    pub words_per_spread: Option<u32>,
    /// A refine's: the outline as it stands, the author's notes and the length asked for.
    pub current_outline: Option<Outline>,
    pub notes: String,
    pub target_chapters: Option<u64>,
    /// The visual bible's: the characters named so far.
    pub characters: Vec<String>,
}

impl StoryContext {
    /// What a stored book tells the planning prompts.
    pub fn of(meta: &Meta, plan: &Value) -> Self {
        let transcript = arr(plan, "messages");
        let band = meta.age_band();
        StoryContext {
            premise: meta.premise.clone(),
            genre: meta.genre.clone(),
            pov: meta.pov.clone(),
            tense: meta.tense.clone(),
            synopsis: meta.synopsis.clone(),
            answers: answers_in(&transcript),
            settled: settled_in(&transcript, &interview::areas(meta.kind(), &meta.genre)),
            transcript,
            brief: crate::plan::brief::current(plan),
            age_label: band.map(|b| b.label.to_string()),
            spreads: band.map(|b| b.spreads),
            words_per_spread: band.map(|b| b.words),
            ..Default::default()
        }
    }
}

/// The answers in an interview transcript: each assistant question
/// immediately followed by the author's answer.
fn answers_in(transcript: &[Value]) -> Vec<Answer> {
    transcript
        .windows(2)
        .filter(|w| w[0]["role"] == "assistant" && w[1]["role"] == "user")
        .map(|w| Answer { question: s(&w[0], "content"), answer: s(&w[1], "content") })
        .collect()
}

impl StoryContext {
    /// What the author said in the interview, for a planning prompt: its notes
    /// when it kept them, every answer otherwise. `blank` stands in for an
    /// answer left empty.
    pub(crate) fn interview(&self, blank: &str) -> String {
        if self.settled.is_empty() { qa_blocks(&self.answers, blank) } else { self.settled.clone() }
    }
}

/// The interview's notes grouped under their areas, then any answer that has
/// no notes because it came before them.
fn settled_in(transcript: &[Value], areas: &[Area]) -> String {
    if !transcript.iter().any(|m| m["role"] == "user" && m.get("noted").is_some()) {
        return String::new();
    }
    let notes = interview::notes(transcript, areas);
    let mut out: Vec<String> = areas
        .iter()
        .filter_map(|a| {
            let facts: Vec<String> = notes.iter().filter(|n| n.area == a.id).map(|n| format!("- {}", n.fact)).collect();
            (!facts.is_empty()).then(|| format!("{}:\n{}", a.label, facts.join("\n")))
        })
        .collect();
    let older: Vec<Answer> = transcript
        .windows(2)
        .filter(|w| w[0]["role"] == "assistant" && w[1]["role"] == "user" && w[1].get("noted").is_none())
        .map(|w| Answer { question: s(&w[0], "content"), answer: s(&w[1], "content") })
        .collect();
    if !older.is_empty() {
        out.push(qa_blocks(&older, ""));
    }
    out.join("\n\n")
}

/// "Q: ...\nA: ..." blocks.
pub(crate) fn qa_blocks(answers: &[Answer], blank: &str) -> String {
    answers.iter().map(|a| format!("Q: {}\nA: {}", a.question, or(&a.answer, blank))).collect::<Vec<_>>().join("\n\n")
}

#[cfg(test)]
mod tests;
