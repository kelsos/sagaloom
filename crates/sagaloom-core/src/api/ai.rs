//! Asking a model from a handler: JSON answers held to a schema, long jobs
//! streamed as progress lines, and answers kept by their inputs so asking
//! again costs nothing.

use super::env_host;
use crate::domain::Meta;
use crate::domain::{Bible, Chapter, Outline, Settings};
use crate::model::answers;
use crate::model::message::Message;
use crate::model::providers::{self, ChatRequest, error_line, provider_for};
use crate::model::schemas::Schema;
use crate::store::{self, Doc};
use crate::{AppState, Error, Result, domain::structure, model::prompts};
use axum::body::{Body, Bytes};
use axum::http::{HeaderValue, header};
use axum::response::Response;
use futures::StreamExt;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// A planning call sends a lot and gets long JSON back: it gets a window of
/// at least 16k whatever the ceiling, room to answer and a cool temperature.
pub(super) fn plan_options(settings: &Settings) -> Value {
    let g = &settings.generation;
    json!({
        "num_ctx": g.num_ctx.max(16384),
        "num_predict": 4096,
        "temperature": 0.5,
        "top_p": g.top_p,
    })
}

/// The options for a short, cool check of the text: the author's window,
/// room for `answer` tokens.
pub(super) fn check_options(settings: &Settings, answer: u32) -> Value {
    json!({ "num_ctx": settings.generation.num_ctx, "num_predict": answer, "temperature": 0.2, "top_p": 0.9 })
}

/// The temperature for a call that reads rather than invents.
pub(super) const READING_TEMPERATURE: f64 = 0.2;

/// One planning call, its answer constrained to `schema`, to whichever
/// provider the model id routes to.
pub(super) async fn ask_json(st: &AppState, book: &str, model: &str, messages: &[Message], schema: &Schema) -> Result<String> {
    let messages = &in_language(st, book, messages.to_vec(), true).await;
    let settings = st.store.settings().await;
    let provider = provider_for(model, &settings, env_host(st))?;
    let mut options = plan_options(&settings);
    if schema.reads() {
        options["temperature"] = json!(READING_TEMPERATURE);
        if let (Some(o), Some(Value::Object(extra))) = (options.as_object_mut(), crate::model::tuning::reading(model)) {
            o.extend(extra);
        }
    }
    provider.chat_once(&st.http, ChatRequest { model, messages, schema: Some(schema), options: &options }).await
}

/// Ask for JSON in `schema`'s shape and read it as `T` (see
/// [`crate::model::answers`]). An answer that can't be read is an error, never an
/// empty answer. Complex shapes that the JSON-handling code still takes are
/// asked for as a `Value`.
pub(super) async fn ask<T: DeserializeOwned>(st: &AppState, book: &str, model: &str, messages: &[Message], schema: &Schema) -> Result<T> {
    answers::read(&ask_json(st, book, model, messages, schema).await?)
}

/// A book's messages, told what language the book is in (see
/// [`crate::model::language`]). `book` is empty for calls about no book.
pub(super) async fn in_language(st: &AppState, book: &str, mut messages: Vec<Message>, json: bool) -> Vec<Message> {
    if !book.is_empty()
        && let Ok(meta) = st.store.meta(book).await
    {
        crate::model::language::tell(&mut messages, &meta.language, json);
    }
    messages
}

/// The stored book as prompt context: meta plus the interview.
pub(super) async fn story(st: &AppState, id: &str) -> Result<(Meta, prompts::StoryContext)> {
    let meta = st.store.meta(id).await?;
    let plan = st.store.read_doc(id, Doc::Plan).await;
    let ctx = prompts::StoryContext::of(&meta, &plan);
    Ok((meta, ctx))
}

/// Reports a long job's progress to the client, one NDJSON line per stage.
#[derive(Clone)]
pub(super) struct Progress(futures::channel::mpsc::UnboundedSender<Bytes>);

impl Progress {
    pub(super) fn stage(&self, name: &str) {
        let _ = self.0.unbounded_send(providers::ndjson(json!({ "stage": name })));
    }

    /// A stage with words for the author: "Reading 42 sentences…".
    pub(super) fn say(&self, name: &str, detail: &str) {
        let _ = self.0.unbounded_send(providers::ndjson(json!({ "stage": name, "detail": detail })));
    }
}

/// Run a long model job as an NDJSON stream: `{"stage"}` lines as it goes,
/// then `{"done": true, "result"}` or an error line. If the client goes away
/// (the author cancelled) the job is dropped, which stops its model calls; a
/// job must therefore finish its writes in a task of their own.
pub(super) fn job_stream<Fut>(job: impl FnOnce(Progress) -> Fut) -> Response
where
    Fut: Future<Output = Result<Value>> + Send + 'static,
{
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let run = job(Progress(tx.clone()));
    // The last line goes through the channel too, so it can't overtake a stage.
    let finish = async move {
        let last = match run.await {
            Ok(result) => providers::ndjson(json!({ "done": true, "result": result })),
            Err(e) => error_line(&e),
        };
        let _ = tx.unbounded_send(last);
    };
    let lines = futures::stream::select(rx.map(Some), futures::stream::once(finish).map(|()| None))
        .filter_map(|line| async move { line.map(Ok::<_, std::convert::Infallible>) });
    let mut res = Response::new(Body::from_stream(lines));
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/x-ndjson; charset=utf-8"));
    res
}

/// The key a model result is kept by: the job, the chapter, and a hash of
/// everything it was made from, with the app's version so that a change to
/// a prompt reads afresh.
pub(super) fn result_key(job: &str, chapter_id: &str, inputs: &Value) -> String {
    let hash = store::version(format!("{}\n{inputs}", env!("CARGO_PKG_VERSION")).as_bytes());
    format!("{job}-{chapter_id}-{hash}")
}

/// The meta that goes into a prompt, less what changes on every save.
pub(super) fn story_meta(meta: &Meta) -> Value {
    let mut m = serde_json::to_value(meta).unwrap_or_default();
    if let Some(o) = m.as_object_mut() {
        for k in ["updatedAt", "createdAt", "tags", "outlineBuiltAnswers"] {
            o.remove(k);
        }
    }
    m
}

/// The result kept under `key`, marked `cached`, unless the request asks
/// to read afresh (`fresh: true`: the author wants another reading).
pub(super) async fn kept_result(st: &AppState, id: &str, key: &str, fresh: bool) -> Option<Value> {
    if fresh {
        return None;
    }
    let mut v = st.store.result(id, key).await?;
    v["cached"] = json!(true);
    Some(v)
}

/// Keep a finished result. Failing to keep it costs only a later reading.
pub(super) async fn keep_result(st: &AppState, id: &str, key: &str, result: &Value) {
    if let Err(e) = st.store.keep_result(id, key, result).await {
        tracing::warn!("could not keep a result: {e}");
    }
}

/// A chapter from the stored outline, with its saved prose.
pub(super) async fn chapter(st: &AppState, id: &str, chapter_id: &str) -> Result<Chapter> {
    let outline = Outline::read(&st.store.read_doc(id, Doc::Outline).await);
    let mut ch = outline.chapter(chapter_id).cloned().ok_or_else(|| Error::NotFound("chapter not found".into()))?;
    ch.content = st.store.read_chapter(id, chapter_id).await;
    Ok(ch)
}

/// A written chapter and the book around it, for reading it against the bible.
pub(super) async fn written(st: &AppState, id: &str, chapter_id: &str) -> Result<(Meta, Chapter, Bible)> {
    let (meta, ch, bible) = tokio::try_join!(st.store.meta(id), chapter(st, id, chapter_id), async { Ok(st.store.bible(id).await) })?;
    if structure::word_count(&ch.content) == 0 {
        return Err(Error::BadRequest("Write some of it first: it's the text that gets read.".into()));
    }
    Ok((meta, ch, bible))
}
