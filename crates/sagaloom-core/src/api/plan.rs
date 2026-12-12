//! Planning a book: the interview, the outline built and refined from it,
//! chapter plans and the page design.

use super::ai::{Progress, ask, ask_json, chapter, job_stream, keep_result, kept_result, result_key, story};
use super::bodies;
use super::extract::{Json, Path};
use super::{ApiResult, Id};
use crate::domain::{Bible, Chapter, Meta, Outline};
use crate::json::{arr, arr_ref, clip, or, s};
use crate::model::message::Message;
use crate::model::schemas;
use crate::store::Doc;
use crate::{AppState, Error, Result, design, domain::structure, kinds, model::answers, model::prompts, plan::interview};
use axum::extract::State;
use axum::response::Response;
use futures::future::join_all;
use serde_json::{Value, json};
use std::collections::HashSet;

pub(super) async fn next_question(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Ask>) -> ApiResult {
    let model = body.model.clone();
    let (meta, ctx) = story(&st, &id).await?;
    let transcript = &ctx.transcript;
    let areas = interview::areas(meta.kind(), &meta.genre);
    let open = interview::open(transcript, &areas);
    let messages = prompts::next_question_messages(&ctx, meta.kind(), &areas, &open);
    let ids: Vec<&str> = areas.iter().map(|a| a.id).collect();
    let schema = schemas::interview(&ids, &open);
    let text = ask_json(&st, &id, &model, &messages, &schema).await?;
    // An answer that can't be read gets the same second chance as a wrong one.
    let first = answers::read(&text).unwrap_or_default();
    let mut result = interview::check(&first, transcript, &areas);

    // A small model may get the story right and still ask about an area that's
    // settled: it's told what was wrong once, then the error shows.
    if let Err(reason) = &result {
        tracing::debug!(%reason, %text, "interview turn sent back");
        let mut repair = messages.clone();
        repair.push(Message::assistant(or(&text, "{}")));
        repair.push(Message::user(format!(
            "That turn doesn't fit: {reason}\nThe question must be about one of the open areas ({}). Return the whole JSON again.",
            open.join(", ")
        )));
        let text = ask_json(&st, &id, &model, &repair, &schema).await?;
        result = interview::check_again(&answers::read(&text).unwrap_or_default(), &first, transcript, &areas);
    }
    let turn = result.map_err(|reason| {
        Error::Upstream(format!("The model asked a question that didn't fit, twice. {reason} Try again, or use a bigger model."))
    })?;
    Ok(Json(json!(turn)))
}

/// Ids of chapters that have prose on disk.
pub(super) async fn written_ids(st: &AppState, id: &str, chapters: &[Chapter]) -> HashSet<String> {
    let ids = join_all(
        chapters.iter().map(|c| async move { (structure::word_count(&st.store.read_chapter(id, &c.id).await) > 0).then(|| c.id.clone()) }),
    )
    .await;
    ids.into_iter().flatten().collect()
}

/// A structure to store: acts, the model's chapters, and what comes with it.
pub(super) struct NewStructure<'a> {
    /// What the change is called in the book's history.
    label: &'a str,
    acts: Vec<Value>,
    planned: &'a [answers::Planned],
    bible: Option<&'a Bible>,
    meta: Value,
    words: &'a [String],
}

/// Store a new structure in one transaction, keeping every written chapter:
/// outline, any merged bible fields, meta changes, and (for picture books)
/// the words of spreads that have none yet. Undoable from the history.
/// Returns the book, how many written chapters were kept, and the snapshot.
pub(super) async fn store_structure(st: &AppState, id: &str, n: NewStructure<'_>) -> Result<(Value, usize, String)> {
    let NewStructure { label, acts, planned, bible, meta, words } = n;
    let mut tx = st.store.begin(id).await?;
    let snapshot = tx.remember(label).await;
    let current = Outline::read(&tx.read(Doc::Outline).await);
    let written = written_ids(st, id, &current.chapters).await;
    let (chapters, kept) = structure::preserve_prose(&current.chapters, &written, &acts, planned);
    let stored = tx.write(Doc::Outline, json!({ "acts": acts, "chapters": chapters })).await?;
    if let Some(generated) = bible {
        let merged = structure::merge_bible(&Bible::read(&tx.read(Doc::Bible).await), generated);
        tx.write(Doc::Bible, merged.to_value()).await?;
    }
    for (ch, text) in arr_ref(&stored, "chapters").iter().zip(words) {
        if !text.trim().is_empty() && !written.contains(&s(ch, "id")) {
            tx.write_chapter(&s(ch, "id"), text.trim()).await?;
        }
    }
    tx.patch_meta(&meta);
    tx.commit().await?;
    Ok((st.store.get_book(id).await?, kept, snapshot))
}

/// Build (or rebuild) the book's structure from the interview and seed the
/// bible: a four-act outline for a novel, a spread plan for a picture book.
/// Streams its stages (`structure`, `bible`, `saving`); see [`job_stream`].
pub(super) async fn build_structure(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Ask>) -> Result<Response> {
    let model = body.model.clone();
    let (meta, ctx) = story(&st, &id).await?;
    let answers = ctx.answers.len();
    if answers == 0 {
        return Err(Error::BadRequest("Answer an interview question first: the outline is built from your answers.".into()));
    }
    Ok(job_stream(move |progress| build(st, id, model, meta, ctx, answers, progress)))
}

pub(super) async fn build(
    st: AppState,
    id: String,
    model: String,
    meta: Meta,
    mut ctx: prompts::StoryContext,
    answers: usize,
    progress: Progress,
) -> Result<Value> {
    progress.stage("structure");
    let kind = meta.kind();
    let (acts, raw, synopsis, refrain, words) = if kind.has_acts {
        let outline: answers::OutlinePlan =
            ask(&st, &id, &model, &crate::plan::brief::lead(prompts::outline_messages(&ctx), &ctx), &schemas::OUTLINE).await?;
        (structure::acts_from(&outline.acts), outline.chapters, outline.synopsis, String::new(), Vec::new())
    } else {
        let band = meta.age_band().unwrap_or(kinds::AGE_BANDS[1]);
        let messages = crate::plan::brief::lead(prompts::spread_plan_messages(&ctx, band.spreads, band.words), &ctx);
        let plan: answers::SpreadPlan = ask(&st, &id, &model, &messages, &schemas::SPREAD_PLAN).await?;
        let spreads = &plan.spreads;
        let raw = spreads
            .iter()
            .enumerate()
            .map(|(i, sp)| answers::Planned {
                title: or(&sp.title, &format!("Spread {}", i + 1)).to_string(),
                summary: sp.art.clone(),
                art: sp.art.clone(),
                act: Some(1),
                beats: Vec::new(),
            })
            .collect();
        let acts = vec![json!({ "id": "act-1", "title": "The book", "subtitle": format!("{} spreads", spreads.len()) })];
        (acts, raw, plan.synopsis.clone(), plan.refrain.clone(), spreads.iter().map(|sp| sp.text.clone()).collect())
    };
    if raw.is_empty() {
        return Err(Error::Upstream(
            "Couldn't build the outline: the model's answer had no chapters. Use a bigger model, or answer a few more interview questions."
                .into(),
        ));
    }
    // The agreed brief's own telling of the story stands as the synopsis.
    let told = crate::plan::brief::section(&ctx.brief, "The story");
    let synopsis = if told.is_empty() { synopsis } else { told };
    ctx.synopsis = synopsis.clone();
    if !kind.has_pov_tense {
        ctx.genre = "picture book".into();
    }
    // A failed bible pass shouldn't throw away a good structure.
    progress.stage("bible");
    let mut generated: Bible = ask(&st, &id, &model, &crate::plan::brief::lead(prompts::bible_seed_messages(&ctx), &ctx), &schemas::BIBLE)
        .await
        .unwrap_or_default();
    generated.refrain = refrain.clone();
    let meta_patch = json!({ "synopsis": synopsis, "outlineBuiltAnswers": answers });
    // Saving finishes even if the author cancels now, so the book is never
    // left half-written.
    progress.stage("saving");
    let (book, kept, snapshot) = tokio::spawn(async move {
        let n = NewStructure {
            label: "Build from the interview",
            acts,
            planned: &raw,
            bible: Some(&generated),
            meta: meta_patch,
            words: &words,
        };
        store_structure(&st, &id, n).await
    })
    .await??;
    Ok(json!({ "book": book, "kept": kept, "refrain": refrain, "snapshot": snapshot }))
}

/// Propose a revised structure from the author's notes. Nothing is stored
/// until the author accepts it through [`apply_structure`]. Streams like
/// [`build_structure`], so it can be cancelled.
pub(super) async fn refine_outline(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Refine>) -> Result<Response> {
    let (meta, ctx) = story(&st, &id).await?;
    Ok(job_stream(move |progress| refine(st, id, body, meta, ctx, progress)))
}

pub(super) async fn refine(
    st: AppState,
    id: String,
    body: bodies::Refine,
    meta: Meta,
    mut ctx: prompts::StoryContext,
    progress: Progress,
) -> Result<Value> {
    progress.stage("structure");
    let outline = st.store.read_doc(&id, Doc::Outline).await;
    ctx.current_outline = Some(Outline::read(&outline));
    ctx.notes = body.notes.clone();
    let target = body.target_chapters;
    ctx.target_chapters = target;
    let schema = schemas::refined_outline(target);
    let d: answers::OutlinePlan =
        ask(&st, &id, &body.model, &crate::plan::brief::lead(prompts::refine_outline_messages(&ctx), &ctx), &schema).await?;
    let raw: Vec<answers::Planned> =
        d.chapters.into_iter().map(|c| answers::Planned { title: structure::clean_title(&c.title), ..c }).collect();
    if raw.is_empty() {
        return Err(Error::Upstream("The model sent back no outline. Put your notes another way, or try a larger model.".into()));
    }
    // A book without acts (a picture book) keeps its one act; models tend to
    // hand back an act per spread.
    let acts = match arr(&outline, "acts") {
        current if !meta.kind().has_acts && !current.is_empty() => current,
        _ => structure::acts_from(&d.acts),
    };
    Ok(json!({ "acts": acts, "chapters": raw }))
}

/// Accept a proposed structure: `{acts, chapters}` as returned by
/// [`refine_outline`].
pub(super) async fn apply_structure(State(st): State<AppState>, Path(id): Id, Json(body): Json<Value>) -> ApiResult {
    let acts = arr(&body, "acts");
    if acts.is_empty() {
        return Err(Error::BadRequest("A structure needs at least one act.".into()));
    }
    let plan: answers::OutlinePlan = serde_json::from_value(body.clone()).unwrap_or_default();
    let (book, kept, snapshot) = store_structure(
        &st,
        &id,
        NewStructure { label: "Accept a refined structure", acts, planned: &plan.chapters, bible: None, meta: json!({}), words: &[] },
    )
    .await?;
    Ok(Json(json!({ "book": book, "kept": kept, "snapshot": snapshot })))
}

/// How a picture book's illustrations stay consistent: a style line and an
/// unchanging look for each character, kept short so a model can't fill the
/// bible with them.
pub(super) async fn plan_visual(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::PlanVisual>) -> ApiResult {
    let (_, mut ctx) = story(&st, &id).await?;
    ctx.characters = body.characters.iter().map(|c| c.name.clone()).collect();
    let d: answers::VisualBible = ask(&st, &id, &body.model, &prompts::visual_bible_messages(&ctx), &schemas::VISUAL_BIBLE).await?;
    Ok(Json(json!({
        "style": clip(&d.style, 400),
        "palette": d.palette.iter().take(8).map(|x| clip(x, 40)).collect::<Vec<_>>(),
        "characters": d.characters.iter().take(20).map(|c| json!({
            "name": clip(&c.name, 80), "look": clip(&c.look, 400),
        })).collect::<Vec<_>>(),
    })))
}

/// Propose a chapter's summary and beats from its prose as written. Nothing
/// is stored: the author sees it against the current plan and accepts it
/// (an outline save). Novels only: a picture book's spread summary is its
/// art direction, not a précis.
pub(super) async fn chapter_plan(
    State(st): State<AppState>,
    Path((id, chapter_id)): Path<(String, String)>,
    Json(body): Json<bodies::Ask>,
) -> ApiResult {
    let meta = st.store.meta(&id).await?;
    if !meta.kind().has_acts {
        return Err(Error::BadRequest("Spreads keep their art direction; there's no summary to update.".into()));
    }
    let ch = chapter(&st, &id, &chapter_id).await?;
    let words = structure::word_count(&ch.content.clone());
    if words == 0 {
        return Err(Error::BadRequest("Write some of it first: the summary is read from the text.".into()));
    }
    let messages = prompts::chapter_plan_messages(&meta, &ch);
    let key = result_key("plan", &chapter_id, &json!({ "model": body.model, "messages": messages }));
    if let Some(hit) = kept_result(&st, &id, &key, body.fresh).await {
        return Ok(Json(hit));
    }
    let beats_of = |d: &answers::ChapterPlan| -> Vec<String> {
        d.beats.iter().map(|b| b.trim()).filter(|b| !b.is_empty()).map(String::from).collect()
    };
    let mut d: answers::ChapterPlan = ask(&st, &id, &body.model, &messages, &schemas::CHAPTER_PLAN).await?;
    // Asked for three to six, a small model now and then closes the list
    // after one. Once more, and the answer with more beats is kept.
    if beats_of(&d).len() < 2 {
        let again: answers::ChapterPlan = ask(&st, &id, &body.model, &messages, &schemas::CHAPTER_PLAN).await?;
        if beats_of(&again).len() > beats_of(&d).len() && !again.summary.trim().is_empty() {
            d = again;
        }
    }
    let summary = d.summary.trim().to_string();
    let beats = beats_of(&d);
    if summary.is_empty() {
        return Err(Error::Upstream("The model sent back no summary. Try again, or use a bigger model.".into()));
    }
    let result = json!({ "summary": summary, "beats": beats, "words": words });
    keep_result(&st, &id, &key, &result).await;
    Ok(Json(result))
}

/// Let the model design the book's pages: `{model, brief}`. The answer is
/// mapped onto a real design and clamped, then stored; returns the design,
/// the model's reasoning and the new version of design.json.
pub(super) async fn suggest_design(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Design>) -> ApiResult {
    let meta = st.store.meta(&id).await?;
    let bible = st.store.bible(&id).await;
    let messages = prompts::design_messages(&meta, &bible, &body.brief);
    // Mapped onto a real design by design.rs, which reads it as JSON.
    let d: Value = ask(&st, &id, &body.model, &messages, &schemas::DESIGN).await?;
    if d.as_object().is_none_or(|o| o.is_empty()) {
        return Err(Error::Upstream("The model sent back no design it could use. Try again, or use a bigger model.".into()));
    }
    // In a task of its own, so a client that leaves can't stop it half-written.
    let store = st.store.clone();
    let book = id.clone();
    let suggestion = d.clone();
    let (stored, versions) = tokio::spawn(async move {
        let mut tx = store.begin(&book).await?;
        let stored = tx.write(Doc::Design, design::from_suggestion(&suggestion, &tx.read(Doc::Design).await)).await?;
        let versions = Value::Object(std::mem::take(&mut tx.written));
        tx.commit().await?;
        Ok::<_, Error>((stored, versions))
    })
    .await??;
    Ok(Json(json!({ "design": stored, "rationale": clip(&s(&d, "rationale"), 400), "versions": versions })))
}
