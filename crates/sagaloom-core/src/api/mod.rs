//! The HTTP API both hosts serve. The AI endpoints are scoped to a book (`/books/{id}/plan/...`) so the
//! server reads the premise, interview, bible and chapter from disk instead of
//! trusting a copy sent by the client.

use self::extract::{Json, Path};
use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, delete, get, patch, post, put};

use serde_json::{Value, json};

use crate::model::providers;
use crate::store::Doc;
use crate::{AppState, Error, Result, design, kinds};

mod ai;
mod assets;
mod bible;
mod bodies;
mod books;
mod checks;
mod extract;
mod kit;
mod meta;
mod models;
mod plan;
mod transfer;
mod writing;

use self::assets::{add_asset, asset_raw, delete_asset, list_assets};
use self::bible::{
    bible_updates, brief_chat, character_chat, character_fields, learn_voice, read_arcs, suggest_threads, tidy_entry, wiki_read,
    wiki_search,
};
use self::books::{
    add_milestone, back_up, create_book, delete_book, delete_chapter, get_book, get_draft, history, keep_draft, list_books, list_drafts,
    list_trash, merge_next, milestones, purge_trash, remove_milestone, rename, replace_text, restore, restore_trash, save_chapter,
    save_notes, snapshot, split_chapter, update_meta, versions, writing_log,
};
use self::checks::{continuity, critique, fix_draft, names, voices};
use self::kit::kit;
use self::meta::{get_settings, info, reset_settings, save_settings, status};
use self::models::{model_report, model_reports, pull_model, warm};
use self::plan::{apply_structure, build_structure, chapter_plan, next_question, plan_visual, refine_outline, suggest_design};
use self::transfer::{export_docx, export_epub, export_zip, import};
use self::writing::{fold_chapter, versions_of, what_if, write, write_preview};

type ApiResult<T = Json<Value>> = Result<T>;

type Id = Path<String>;

pub fn router(state: AppState) -> Router {
    let books = Router::new()
        .route("/", get(list_books).post(create_book))
        .route("/{id}", get(get_book).delete(delete_book))
        .route("/{id}/meta", patch(update_meta))
        .route("/{id}/versions", get(versions))
        .route("/{id}/history", get(history).post(snapshot))
        .route("/{id}/history/{snapshot}/restore", post(restore))
        .route("/{id}/bible", doc_routes(Doc::Bible))
        .route("/{id}/outline", doc_routes(Doc::Outline))
        .route("/{id}/plan", doc_routes(Doc::Plan))
        .route("/{id}/design", doc_routes(Doc::Design))
        .route("/{id}/art", doc_routes(Doc::Art))
        .route("/{id}/notes", put(save_notes))
        .route("/{id}/chapters/{chapter}", put(save_chapter).delete(delete_chapter))
        .route("/{id}/chapters/{chapter}/plan", post(chapter_plan))
        .route("/{id}/chapters/{chapter}/bible-updates", post(bible_updates))
        .route("/{id}/chapters/{chapter}/continuity", post(continuity))
        .route("/{id}/chapters/{chapter}/critique", post(critique))
        .route("/{id}/chapters/{chapter}/fix", post(fix_draft))
        .route("/{id}/chapters/{chapter}/arcs", post(read_arcs))
        .route("/{id}/chapters/{chapter}/voices", post(voices))
        .route("/{id}/what-if", post(what_if))
        .route("/{id}/write/versions", post(versions_of))
        .route("/{id}/warm", post(warm))
        .route("/{id}/milestones", get(milestones).post(add_milestone))
        .route("/{id}/milestones/{milestone}", delete(remove_milestone))
        .route("/{id}/export.docx", get(export_docx))
        .route("/{id}/kit", post(kit))
        .route("/{id}/names", post(names))
        .route("/{id}/wiki/read", post(wiki_read))
        .route("/{id}/character/chat", post(character_chat))
        .route("/{id}/brief/chat", post(brief_chat))
        .route("/{id}/character/fields", post(character_fields))
        .route("/{id}/bible/tidy", post(tidy_entry))
        .route("/{id}/voice", post(learn_voice))
        .route("/{id}/rename", post(rename))
        .route("/{id}/replace", post(replace_text))
        .route("/{id}/threads/suggest", post(suggest_threads))
        .route("/{id}/chapters/{chapter}/split", post(split_chapter))
        .route("/{id}/chapters/{chapter}/drafts", get(list_drafts).post(keep_draft))
        .route("/{id}/chapters/{chapter}/drafts/{draft}", get(get_draft))
        .route("/{id}/chapters/{chapter}/merge-next", post(merge_next))
        .route("/{id}/assets", get(list_assets).post(add_asset).layer(DefaultBodyLimit::max(RAW_LIMIT)))
        .route("/{id}/assets/{asset}/raw", get(asset_raw))
        .route("/{id}/assets/{asset}", delete(delete_asset))
        .route("/{id}/export.epub", get(export_epub))
        .route("/{id}/export.zip", get(export_zip))
        .route("/{id}/plan/next-question", post(next_question))
        .route("/{id}/plan/build", post(build_structure))
        .route("/{id}/plan/refine-outline", post(refine_outline))
        .route("/{id}/plan/apply", post(apply_structure))
        .route("/{id}/plan/visual", post(plan_visual))
        .route("/{id}/summary", post(fold_chapter))
        .route("/{id}/design/suggest", post(suggest_design))
        .route("/{id}/write", post(write))
        .route("/{id}/write/preview", post(write_preview));

    let api = Router::new()
        .route("/info", get(info))
        .route("/status", get(status))
        .route("/catalog", get(|| async { Json(kinds::catalog()) }))
        .route("/cloud/services", get(|| async { Json(json!({ "services": providers::cloud_services() })) }))
        .route("/settings", get(get_settings).put(save_settings))
        .route("/settings/reset", post(reset_settings))
        .route("/design/catalog", get(|| async { Json(design::catalog()) }))
        .route("/design/preset/{id}", get(|Path(id): Id| async move { Json(design::preset_design(&id)) }))
        .route("/import", post(import).layer(DefaultBodyLimit::max(RAW_LIMIT)))
        .route("/backup", post(back_up))
        .route("/writing-log", get(writing_log))
        .route("/trash", get(list_trash))
        .route("/trash/{trash}/restore", post(restore_trash))
        .route("/trash/{trash}", delete(purge_trash))
        .route("/models/reports", get(model_reports))
        .route("/models/report", post(model_report))
        .route("/models/pull", post(pull_model))
        .route("/wiki/search", get(wiki_search))
        .nest("/books", books)
        .fallback(|| async { Error::NotFound("no such endpoint".into()) })
        .layer(DefaultBodyLimit::max(JSON_LIMIT));

    Router::new().nest("/api", api).with_state(state)
}

/// Imports and art uploads arrive as raw bodies: a whole library, or a large picture.
const RAW_LIMIT: usize = 256 * 1024 * 1024;
/// Everything else is JSON from the editor; a long book's outline with every
/// chapter in it is a few megabytes.
const JSON_LIMIT: usize = 32 * 1024 * 1024;

/// GET, PUT (replace) and PATCH (merge fields) for one JSON document.
/// Writes honour `If-Match` and answer with the new `ETag`.
fn doc_routes(doc: Doc) -> MethodRouter<AppState> {
    get(move |State(st): State<AppState>, Path(id): Id| async move { ApiResult::Ok(Json(st.store.get_doc(&id, doc).await?)) })
        .put(move |State(st): State<AppState>, Path(id): Id, headers: HeaderMap, Json(body): Json<Value>| async move {
            let (v, ver) = st.store.save_doc(&id, doc, body, if_match(&headers).as_deref()).await?;
            ApiResult::Ok(tagged(&ver, Json(v)))
        })
        .patch(move |State(st): State<AppState>, Path(id): Id, headers: HeaderMap, Json(body): Json<Value>| async move {
            let (v, ver) = st.store.patch_doc(&id, doc, &body, if_match(&headers).as_deref()).await?;
            ApiResult::Ok(tagged(&ver, Json(v)))
        })
}

/// The version a save is based on, from `If-Match` (quotes and a weak `W/`
/// prefix removed). `*` and a missing header mean "whatever is there".
fn if_match(headers: &HeaderMap) -> Option<String> {
    let v = headers.get(header::IF_MATCH)?.to_str().ok()?.trim();
    let v = v.trim_start_matches("W/").trim_matches('"');
    (!v.is_empty() && v != "*").then(|| v.to_string())
}

/// A response carrying a file's new version as its `ETag`.
fn tagged(version: &str, body: impl IntoResponse) -> Response {
    let etag = HeaderValue::from_str(&format!("\"{version}\"")).expect("versions are hex");
    ([(header::ETAG, etag)], body).into_response()
}

fn ok() -> Json<Value> {
    Json(json!({ "ok": true }))
}

fn env_host(st: &AppState) -> Option<&str> {
    st.config.ollama_env.as_deref()
}
