//! The kinds of book Sagaloom plans: a novel, written in chapters, and a
//! picture book, written in spreads. Their interviews, prompts and page
//! designs differ; on disk a spread is kept as a chapter, so both store alike.

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize, Clone, Copy, PartialEq)]
pub struct AgeBand {
    pub id: &'static str,
    pub label: &'static str,
    pub spreads: u32,
    pub words: u32,
}

pub const AGE_BANDS: [AgeBand; 3] = [
    AgeBand { id: "board", label: "Board book, ages 0 to 3", spreads: 8, words: 12 },
    AgeBand { id: "picture", label: "Picture book, ages 3 to 6", spreads: 14, words: 45 },
    AgeBand { id: "early", label: "Early reader, ages 5 to 8", spreads: 16, words: 90 },
];

/// A kind of book. Everything that differs between kinds lives here, so the
/// UI and the planner read it rather than branching on "is this a picture
/// book". It's sent to the client as-is through [`catalog`].
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kind {
    pub id: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub unit: &'static str,
    pub units: &'static str,
    pub target_units: u32,
    pub unit_words: u32,
    pub illustrated: bool,
    /// Whether the structure has acts and can be refined with notes.
    pub has_acts: bool,
    /// Whether POV, tense and genre apply.
    pub has_pov_tense: bool,
    pub design_preset: &'static str,
    /// Wording for the structure view.
    pub structure_title: &'static str,
    pub structure_nav: &'static str,
    pub build_label: &'static str,
    pub rebuild_label: &'static str,
    pub empty_title: &'static str,
    pub empty_hint: &'static str,
    pub editor_placeholder: &'static str,
}

pub(crate) const NOVEL: Kind = Kind {
    id: "novel",
    label: "Novel or short story",
    hint: "Chapters in acts, from a short story to a long novel.",
    unit: "chapter",
    units: "chapters",
    target_units: 16,
    unit_words: 2500,
    illustrated: false,
    has_acts: true,
    has_pov_tense: true,
    design_preset: "classic",
    structure_title: "Outline",
    structure_nav: "Outline",
    build_label: "Build outline & bible",
    rebuild_label: "Rebuild from interview",
    empty_title: "Nothing outlined yet",
    empty_hint: "Answer a few interview questions, then build the outline and bible from them.",
    editor_placeholder: "Begin…",
};

pub(crate) const PICTURE: Kind = Kind {
    id: "picture",
    label: "Picture book",
    hint: "Spreads and pictures, a few hundred words, made to read aloud.",
    unit: "spread",
    units: "spreads",
    target_units: 14,
    unit_words: 45,
    illustrated: true,
    has_acts: false,
    has_pov_tense: false,
    design_preset: "storybook",
    structure_title: "The spreads",
    structure_nav: "Spreads",
    build_label: "Plan the spreads",
    rebuild_label: "Re-plan from interview",
    empty_title: "No spreads planned yet",
    empty_hint: "Answer a few interview questions, then plan the book one spread at a time.",
    editor_placeholder: "The words on this spread…",
};

const KINDS: [&Kind; 2] = [&NOVEL, &PICTURE];

pub fn kind_by_id(id: &str) -> &'static Kind {
    KINDS.into_iter().find(|k| k.id == id).unwrap_or(&NOVEL)
}

/// An age band by id; the middle one when it isn't one of them.
pub fn age_band_by_id(id: &str) -> AgeBand {
    AGE_BANDS.iter().copied().find(|a| a.id == id).unwrap_or(AGE_BANDS[1])
}

/// Everything the UI needs to know about kinds of book, so it never keeps its
/// own copy: kinds, age bands, interview areas and act colours.
pub fn catalog() -> Value {
    serde_json::json!({
        "kinds": KINDS,
        "ages": AGE_BANDS,
        "areas": crate::plan::interview::catalog(),
        "actColors": crate::store::ACT_COLORS,
        "languages": crate::model::language::LANGUAGES,
    })
}
