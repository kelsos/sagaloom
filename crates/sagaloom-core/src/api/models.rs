//! Local models: pulling them, warming them up and the report card of how each
//! did.

use super::ai::{ask_json, job_stream};
use super::bodies;
use super::extract::{Json, Path};
use super::writing::prepare_write;
use super::{ApiResult, Id, env_host};
use crate::json::s;
use crate::model::providers::{ChatRequest, provider_for};
use crate::model::schemas;
use crate::writing::context::WriteBody;
use crate::{AppState, Error, Result};
use axum::extract::State;
use axum::response::Response;
use serde_json::{Value, json};

/// Where report cards are kept: beside the settings, not in them, so one
/// that finishes while the settings are open isn't saved over.
pub(super) fn reports_path(st: &AppState) -> std::path::PathBuf {
    st.store.settings_path.with_file_name("model-reports.json")
}

pub(super) static REPORTS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(super) async fn model_reports(State(st): State<AppState>) -> ApiResult {
    let reports = tokio::fs::read(reports_path(&st)).await.ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or(json!({}));
    Ok(Json(json!({ "reports": reports })))
}

/// Test one model on what Sagaloom asks of it (checking, reading, writing)
/// and keep its report card.
pub(super) async fn model_report(State(st): State<AppState>, Json(body): Json<bodies::Ask>) -> Result<Response> {
    let model = body.model.clone();
    if model.trim().is_empty() {
        return Err(Error::BadRequest("Choose a model to test.".into()));
    }
    Ok(job_stream(move |progress| async move {
        use crate::model::report;
        progress.say("checking", "Checking a sentence against the bible…");
        let mut answers = Vec::new();
        for (sentence, _) in report::CHECKS {
            let text = ask_json(&st, "", &model, &report::checking_messages(sentence), &schemas::REPORT_CHECK).await?;
            // An answer that can't be read is graded as no answer.
            answers.push(crate::model::answers::read::<crate::model::answers::ReportCheck>(&text).ok().and_then(|d| d.contradiction));
        }
        let checking = report::grade_checking(&answers);

        progress.say("reading", "Reading a passage for the bible…");
        let text = ask_json(&st, "", &model, &report::reading_messages(), &schemas::REPORT_READ).await?;
        // An answer that can't be read is graded as an empty one.
        let d = crate::model::answers::read(&text).unwrap_or_default();
        let reading = report::grade_reading(&d);

        progress.say("writing", "Writing a paragraph…");
        let settings = st.store.settings().await;
        let provider = provider_for(&model, &settings, env_host(&st))?;
        let options = json!({ "num_ctx": settings.generation.num_ctx, "num_predict": 400, "temperature": 0.8, "top_p": 0.9 });
        let started = std::time::Instant::now();
        let messages = report::writing_messages();
        let text =
            provider.chat_once(&st.http, ChatRequest { model: &model, messages: &messages, schema: None, options: &options }).await?;
        let writing = report::grade_writing(&text, started.elapsed().as_secs_f64());

        let card = json!({ "checking": checking, "reading": reading, "writing": writing, "at": chrono::Utc::now().to_rfc3339() });
        let _held = REPORTS.lock().await;
        let path = reports_path(&st);
        let mut all = tokio::fs::read(&path).await.ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or(json!({}));
        all[&model] = card.clone();
        crate::store::write_json(&path, &all).await?;
        Ok(json!({ "model": model, "report": card }))
    }))
}

/// Install a model into Ollama: `{model}`, its download streamed as
/// `{"stage": "pulling", "detail": "Downloading… 45% of 4.7 GB"}` lines.
pub(super) async fn pull_model(State(st): State<AppState>, Json(body): Json<bodies::Ask>) -> Result<Response> {
    let model = body.model.clone().trim().to_string();
    if model.is_empty() || model.contains(char::is_whitespace) {
        return Err(Error::BadRequest("Name a model from the Ollama library, such as hermes3:8b.".into()));
    }
    let settings = st.store.settings().await;
    let provider = provider_for(&model, &settings, env_host(&st))?;
    Ok(job_stream(move |progress| async move {
        let mut said = String::new();
        provider
            .pull(&st.http, &model, |v| {
                let (done, total) = (v["completed"].as_f64().unwrap_or(0.0), v["total"].as_f64().unwrap_or(0.0));
                let detail = if total > 0.0 {
                    format!("Downloading {model}: {:.0}% of {:.1} GB", 100.0 * done / total, total / 1e9)
                } else {
                    format!("{model}: {}", s(v, "status"))
                };
                if detail != said {
                    progress.say("pulling", &detail);
                    said = detail;
                }
            })
            .await?;
        Ok(json!({ "model": model }))
    }))
}

/// Get the writing model ready for this chapter, as Continue would send it:
/// `{model, chapterId}`. See [`providers::Provider::warm`].
pub(super) async fn warm(State(st): State<AppState>, Path(id): Id, Json(mut body): Json<WriteBody>) -> ApiResult {
    body.action = "continue".into();
    let (provider, messages, _, options) = prepare_write(&st, &id, &body).await?;
    let model = body.model.clone();
    let began = std::time::Instant::now();
    provider.warm(&st.http, ChatRequest { model: &model, messages: &messages, schema: None, options: &options }).await?;
    Ok(Json(json!({ "ok": true, "ms": began.elapsed().as_millis() as u64 })))
}
