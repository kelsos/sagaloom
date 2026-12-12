//! Writing in the editor: continuing, rewriting, revising and variants
//! streamed from the model, what-if directions and folding a chapter into the
//! story so far.

use super::ai::{ask, chapter};
use super::bodies;
use super::extract::{Json, Path};
use super::{ApiResult, Id, env_host};
use crate::domain::{Bible, Outline, PartRecap};
use crate::json::{num, overlay};
use crate::model::answer::{ASKS_FOR_MORE, first_paragraph, paragraph_end};
use crate::model::message::Messages;
use crate::model::providers::{self, ChatRequest, error_line, provider_for};
use crate::model::schemas;
use crate::store::Doc;
use crate::writing::context::{self, Action, ChapterPlan, WriteBody, WriteCtx, WriteRequest, write_messages};
use crate::{AppState, Error, Result, domain::structure, model::answers, model::prompts, writing::memory, writing::relevance};
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::response::Response;
use futures::StreamExt;
use futures::future::join_all;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Recap a chapter for the story so far (see [`crate::writing::memory`]): the whole
/// chapter, a stretch at a time, each stretch read with the recap of the
/// ones before it. The recap and how many words it covers go on the
/// chapter in outline.json, and bible.json's `runningSummary` is rebuilt
/// from every chapter's recap, in one transaction. Each stretch's recap is
/// kept too (`recapParts`), so a stretch unchanged since the last time is
/// not read again: a long chapter can be recapped as it's written.
pub(super) async fn fold_chapter(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Fold>) -> ApiResult {
    let chapter_id = body.chapter_id.clone();
    let ch = chapter(&st, &id, &chapter_id).await?;
    let text = ch.content.clone();
    let title = ch.title.clone();
    let parts = memory::parts(&text, memory::PART_WORDS);
    let kept = ch.recap_parts.clone();
    let mut recap: Vec<String> = Vec::new();
    let mut stretches: Vec<PartRecap> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let print = memory::part_print(part);
        let said = match kept.iter().find(|p| p.print == print && !p.recap.trim().is_empty()) {
            Some(p) => p.recap.trim().to_string(),
            None => {
                let messages = prompts::recap_messages(&title, part, &recap.join(" "), i + 1, parts.len());
                let d: answers::Summary = ask(&st, &id, &body.model, &messages, &schemas::SUMMARY).await?;
                d.summary.trim().to_string()
            }
        };
        stretches.push(PartRecap { print, recap: said.clone() });
        if !said.is_empty() {
            recap.push(said);
        }
    }
    if recap.is_empty() {
        return Err(Error::Upstream("The model returned an empty summary.".into()));
    }
    let recap = recap.join(" ");
    let words = structure::word_count(&text);
    let print = memory::fingerprint(&text);
    let tell = {
        let (chapter_id, recap, print, stretches) = (chapter_id.clone(), recap.clone(), print.clone(), stretches.clone());
        move |outline: &mut Outline| {
            if let Some(c) = outline.chapters.iter_mut().find(|c| c.id == chapter_id) {
                c.recap = recap.clone();
                c.summarized_words = words.into();
                c.summarized_print = print.clone();
                c.recap_parts = stretches.clone();
            }
        }
    };
    // The act, once every chapter in it has a recap: read now, before the
    // book is locked for writing. A failed act recap leaves the chapter's.
    let act = {
        let mut outline = st.store.outline(&id).await;
        tell(&mut outline);
        act_recap(&st, &id, &body.model, &outline, &ch.act_id).await
    };
    // In a task of its own: an author who closes the page now can't leave
    // the outline written and the bible not.
    let (store, book, act_id) = (st.store.clone(), id.clone(), ch.act_id.clone());
    let (outline, summary, versions) = tokio::spawn(async move {
        let mut tx = store.begin(&book).await?;
        let mut outline = Outline::read(&tx.read(Doc::Outline).await);
        tell(&mut outline);
        if let Some((recap, print)) = act
            && let Some(a) = outline.acts.iter_mut().find(|a| a.id == act_id)
        {
            (a.recap, a.recap_print) = (recap, print);
        }
        let summary = memory::story_so_far(&memory::recaps_before(&outline, ""), &memory::act_recaps(&outline), memory::BOOK_WORDS);
        tx.write(Doc::Outline, outline.to_value()).await?;
        let bible = overlay(&tx.read(Doc::Bible).await, Some(&json!({ "runningSummary": summary })));
        tx.write(Doc::Bible, bible).await?;
        let versions = Value::Object(std::mem::take(&mut tx.written));
        tx.commit().await?;
        Ok::<_, Error>((outline, summary, versions))
    })
    .await??;
    let acts: Vec<Value> = outline.acts.iter().map(|a| json!({ "id": a.id, "recap": a.recap, "recapPrint": a.recap_print })).collect();
    Ok(Json(json!({
        "recap": recap, "runningSummary": summary, "summarizedWords": words, "summarizedPrint": print,
        "recapParts": stretches, "acts": acts, "versions": versions,
    })))
}

/// A new recap for `act` and the print of the chapter recaps it was written
/// from, when every chapter in it has a recap and the act's own recap was
/// written from others. None when there's nothing to do or the model fails.
async fn act_recap(st: &AppState, id: &str, model: &str, outline: &Outline, act: &str) -> Option<(String, String)> {
    let material = memory::act_material(outline, act)?;
    let a = outline.acts.iter().find(|a| a.id == act)?;
    let print = memory::act_print(&material.iter().map(|(_, r)| *r).collect::<Vec<_>>());
    if a.recap_print == print && !a.recap.trim().is_empty() {
        return None;
    }
    let messages = prompts::act_recap_messages(&memory::act_label(a), &material);
    let d: answers::Summary = ask(st, id, model, &messages, &schemas::SUMMARY).await.ok()?;
    let recap = d.summary.trim().to_string();
    let total = material.iter().map(|(_, r)| structure::word_count(r)).sum();
    memory::act_recap_fits(&recap, total).then_some((recap, print))
}

/// Generate for a chapter. The body names the chapter, the action and where
/// in the saved prose it applies (`start`/`end` for a passage, `caret` for an
/// insertion); the server slices the text and assembles the three-layer
/// context itself, then streams the model's NDJSON back. A failure mid-stream
/// arrives as a final `{"error", "code"}` line.
pub(super) async fn write(State(st): State<AppState>, Path(id): Id, Json(body): Json<WriteBody>) -> Result<Response> {
    let (provider, messages, context, options) = prepare_write(&st, &id, &body).await?;
    let head = providers::ndjson(json!({ "context": context }));
    let stream =
        provider.chat_stream(&st.http, ChatRequest { model: &body.model, messages: &messages, schema: None, options: &options }).await?;
    let stream =
        if context["oneParagraph"] == true { first_paragraph(stream, context["cutAtWords"].as_u64().map(|n| n as usize)) } else { stream };
    let stream = futures::stream::once(async { head })
        .chain(stream.map(|r| r.unwrap_or_else(|e| error_line(&e))))
        .map(Ok::<_, std::convert::Infallible>);
    let mut res = Response::new(Body::from_stream(stream));
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/x-ndjson; charset=utf-8"));
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok(res)
}

/// Three directions the story could take from the end of the chapter's
/// text: `{chapterId, model, instruction?}` → `{directions: [{title, what}]}`.
/// It is sent what a continuation is, with the writer's own options, so a
/// model that has just continued the chapter has read all but the task.
pub(super) async fn what_if(State(st): State<AppState>, Path(id): Id, Json(mut body): Json<WriteBody>) -> ApiResult {
    body.action = "whatif".into();
    let (provider, messages, _, mut options) = prepare_write(&st, &id, &body).await?;
    options["num_predict"] = json!(800);
    let model = body.model.clone();
    let ask = || async {
        let text = provider
            .chat_once(&st.http, ChatRequest { model: &model, messages: &messages, schema: Some(&schemas::WHAT_IF), options: &options })
            .await?;
        let d: answers::WhatIf = answers::read(&text)?;
        let mut seen = HashSet::new();
        Ok::<Vec<Value>, Error>(
            d.directions
                .iter()
                .filter_map(|x| {
                    let title = x.title.trim().trim_end_matches('.').to_string();
                    let what = x.what.trim().to_string();
                    (!title.is_empty() && !what.is_empty() && seen.insert(title.to_lowercase()))
                        .then(|| json!({ "title": title, "what": what }))
                })
                .take(3)
                .collect(),
        )
    };
    let mut directions = ask().await?;
    // A quote in the text can end the model's list after one direction
    // (gemma3:4b closes a string with a curly one): once more, and the
    // longer list is kept.
    if directions.len() < 2 {
        let again = ask().await.unwrap_or_default();
        if again.len() > directions.len() {
            directions = again;
        }
    }
    if directions.is_empty() {
        return Err(Error::Upstream("The model offered no directions. Try again, or use a bigger model.".into()));
    }
    Ok(Json(json!({ "directions": directions })))
}

/// Three ways to write a selected passage: the body is a rewrite's
/// (`chapterId`, `start`, `end`, `instruction`), answered with `{versions}`,
/// each ready to put in place of the passage.
pub(super) async fn versions_of(State(st): State<AppState>, Path(id): Id, Json(mut body): Json<WriteBody>) -> ApiResult {
    body.action = "variants".into();
    let (provider, messages, _, mut options) = prepare_write(&st, &id, &body).await?;
    // Three passages at once, and different from each other.
    let room = num(&options, "num_predict").unwrap_or(700.0).max(700.0) * 3.0;
    options["num_predict"] = json!(room.min(3000.0) as u64);
    options["temperature"] = json!(num(&options, "temperature").unwrap_or(0.8).max(0.9));
    let model = body.model.clone();
    let text = provider
        .chat_once(&st.http, ChatRequest { model: &model, messages: &messages, schema: Some(&schemas::VERSIONS), options: &options })
        .await?;
    let mut seen = HashSet::new();
    let versions: Vec<String> = answers::read::<answers::Versions>(&text)?
        .versions
        .iter()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && seen.insert(v.to_lowercase()))
        .take(3)
        .collect();
    if versions.is_empty() {
        return Err(Error::Upstream("The model gave no versions. Try again, or use a bigger model.".into()));
    }
    Ok(Json(json!({ "versions": versions })))
}

/// What a generation would carry, without running it: the same body as
/// `write`, answered with its context line (bible entries, tokens of room,
/// what would be left out). For the meter beside the writing actions.
pub(super) async fn write_preview(State(st): State<AppState>, Path(id): Id, Json(body): Json<WriteBody>) -> ApiResult {
    Ok(Json(prepare_write(&st, &id, &body).await?.2))
}

/// The provider, messages and context line for a generation, and the
/// options to send with them.
pub(super) async fn prepare_write(st: &AppState, id: &str, body: &WriteBody) -> Result<(providers::Provider, Messages, Value, Value)> {
    let settings = st.store.settings().await;
    let model = body.model.clone();
    let chapter_id = body.chapter_id.clone();
    let (meta, ch, bible, outline) =
        tokio::try_join!(st.store.meta(id), chapter(st, id, &chapter_id), async { Ok(st.store.bible(id).await) }, async {
            Ok(st.store.outline(id).await)
        })?;
    let text = ch.content.clone();
    let at = |n: &Option<serde_json::Number>| {
        n.as_ref().and_then(serde_json::Number::as_f64).map(|n| structure::byte_index(&text, n.max(0.0) as usize))
    };
    let action = body.action.clone();
    let (prior, selection, following) = match (action.as_str(), at(&body.start), at(&body.end)) {
        ("rewrite" | "expand" | "revise" | "variants", Some(a), Some(b)) if a <= b => (&text[..a], &text[a..b], &text[b..]),
        ("describe", Some(a), _) => (&text[..a], "", ""),
        _ => (text.as_str(), "", ""),
    };
    let c = &settings.context;
    let mut ctx = WriteCtx {
        local_words: c.prose_words.max(100) as usize,
        include_bible: c.include_bible,
        include_summary: c.include_summary,
        summary_words: usize::MAX,
    };
    let mut req = WriteRequest {
        meta,
        action: Action::parse(&action),
        chapter: Some(ChapterPlan {
            title: ch.title.clone(),
            summary: ch.summary.clone(),
            beats: ch.beats.clone(),
            art: ch.art.clone(),
            pov: ch.pov.clone(),
            when: ch.when.clone(),
            threads: context::chapter_threads(&bible, &outline, &chapter_id),
            arcs: context::chapter_arcs(&bible, &chapter_id),
        }),
        prior: prior.to_string(),
        selection: selection.to_string(),
        following: following.to_string(),
        instruction: body.instruction.clone(),
        notes: body.notes.clone(),
        previous_attempt: body.previous_attempt.clone(),
        recaps: memory::recaps_before(&outline, &chapter_id),
        acts: memory::act_recaps(&outline),
        chapter_parts: ch.recap_parts.clone(),
        passages: Vec::new(),
        bible: Bible::default(),
    };
    let (bible, later) = relevance::as_of(&bible, &outline, &chapter_id);
    let focused = relevance::focus(&bible, &context::scene_text(&req), &later, c.focus_bible);
    req.bible = focused.bible;
    // What the scene calls back to in earlier chapters, found by the rare
    // words it shares with them. The scene is read from the prose that goes
    // with the request, whose window moves only now and then, so the
    // passages (and the prompt before the prose) hold still while it does.
    if ctx.include_summary && !req.meta.is_picture() {
        let earlier =
            join_all(outline.before(&chapter_id).iter().map(|c| async move { (c.title.clone(), st.store.read_chapter(id, &c.id).await) }))
                .await;
        let plan = req.chapter.as_ref().map(|c| format!("{}\n{}", c.summary, c.beats.join("\n"))).unwrap_or_default();
        let scene = [plan.as_str(), &context::anchored_tail(&req.prior, ctx.local_words), &req.selection, &req.instruction].join("\n");
        req.passages = memory::recall(&earlier, &scene, 4);
    }
    // A revision is about as long as its passage: room for three times
    // that, so a note asking for more still fits but a model that runs on
    // can't turn a sentence into a page.
    let mut generation = settings.generation.clone();
    if action == "revise" {
        let room = 60 + 4 * selection.split_whitespace().count() as u32;
        let set = if generation.num_predict > 0 { generation.num_predict } else { u32::MAX };
        generation.num_predict = set.min(room);
    }
    let provider = provider_for(&model, &settings, env_host(st))?;
    let options = &generation.options();
    let limit = provider.limit(&st.http, &model, options).await;
    let ratio = provider.ratio(&model);
    let (messages, left_out) = match limit {
        // Room in estimated tokens: what this model's answers have shown
        // its tokenizer takes over the estimate comes off first.
        Some(l) => context::fit_write(&mut req, &mut ctx, (l.saturating_sub(providers::answer_room(options)) as f64 / ratio) as u64),
        None => (write_messages(&req, &ctx), vec![]),
    };
    // A sentence on the book's language, outside what was fitted: it's short.
    let mut messages = messages;
    crate::model::language::tell(&mut messages, &req.meta.language, false);
    // The first line says what went with the request: which bible entries,
    // how much of the model's room it took, and what was left out to fit.
    let used = if ctx.include_bible { focused.used } else { vec![] };
    let mut context = json!({
        "bible": used, "of": focused.total,
        "tokens": (providers::prompt_tokens(&messages, None) as f64 * ratio).ceil() as u64, "limit": limit, "leftOut": left_out,
    });
    // A passage without a paragraph break comes back as one paragraph.
    if matches!(action.as_str(), "rewrite" | "revise") && !selection.trim().is_empty() && paragraph_end("", selection.trim()).is_none() {
        context["oneParagraph"] = json!(true);
        // A revision says the passage again, changed, in about as many
        // words, unless the notes ask for more.
        let asked = format!("{} {}", body.notes, body.instruction);
        if action == "revise" && !ASKS_FOR_MORE.is_match(&asked) {
            context["cutAtWords"] = json!((selection.split_whitespace().count() * 3).div_ceil(4).max(1));
        }
    }
    Ok((provider, messages.to_vec(), context, options.clone()))
}
