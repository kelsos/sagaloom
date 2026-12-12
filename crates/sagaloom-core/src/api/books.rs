//! Books, chapters, drafts, history and milestones: the author's own work,
//! stored as written.

use super::bodies;
use super::extract::{Json, Path};
use super::{ApiResult, Id, if_match, ok, tagged};
use crate::domain::edit;
use crate::json::{clip, or};
use crate::store;
use crate::{AppState, Error};
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use serde_json::{Value, json};

pub(super) async fn list_books(State(st): State<AppState>) -> ApiResult {
    Ok(Json(json!({ "books": st.store.list_books().await? })))
}

pub(super) async fn create_book(State(st): State<AppState>, Json(body): Json<Value>) -> ApiResult {
    Ok(Json(st.store.create_book(&body).await?))
}

pub(super) async fn get_book(State(st): State<AppState>, Path(id): Id) -> ApiResult {
    Ok(Json(st.store.get_book(&id).await?))
}

pub(super) async fn delete_book(State(st): State<AppState>, Path(id): Id) -> ApiResult {
    let trash = st.store.delete_book(&id).await?;
    Ok(Json(json!({ "ok": true, "trashId": trash })))
}

/// Words added each day across every book, the last 30 days.
pub(super) async fn writing_log(State(st): State<AppState>) -> Json<Value> {
    Json(st.store.writing_log(30).await)
}

/// Back up every book changed since its last backup, now.
pub(super) async fn back_up(State(st): State<AppState>) -> ApiResult {
    Ok(Json(crate::io::backup::run(&st.store, true).await?))
}

pub(super) async fn list_trash(State(st): State<AppState>) -> ApiResult {
    Ok(Json(json!({ "books": st.store.list_trash().await?, "days": store::TRASH_DAYS })))
}

pub(super) async fn restore_trash(State(st): State<AppState>, Path(trash): Path<String>) -> ApiResult {
    Ok(Json(st.store.restore_trash(&trash).await?))
}

pub(super) async fn purge_trash(State(st): State<AppState>, Path(trash): Path<String>) -> ApiResult {
    st.store.purge_trash(&trash).await?;
    Ok(ok())
}

pub(super) async fn update_meta(State(st): State<AppState>, Path(id): Id, Json(body): Json<Value>) -> ApiResult {
    Ok(Json(st.store.update_meta(&id, &body).await?))
}

pub(super) async fn history(State(st): State<AppState>, Path(id): Id) -> ApiResult {
    Ok(Json(json!({ "history": st.store.history(&id).await? })))
}

/// Snapshot the outline before a change the client makes itself: `{label}`.
pub(super) async fn snapshot(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Label>) -> ApiResult {
    Ok(Json(json!({ "snapshot": st.store.snapshot(&id, or(&body.label, "Snapshot")).await? })))
}

/// Restore a snapshot; `If-Match` is the outline's version. Returns the book,
/// what was kept as it is (edited since), and a snapshot to undo the restore.
pub(super) async fn restore(State(st): State<AppState>, Path((id, snap)): Path<(String, String)>, headers: HeaderMap) -> ApiResult {
    let (kept, undo) = st.store.restore(&id, &snap, if_match(&headers).as_deref()).await?;
    Ok(Json(json!({ "book": st.store.get_book(&id).await?, "kept": kept, "snapshot": undo })))
}

pub(super) async fn versions(State(st): State<AppState>, Path(id): Id) -> ApiResult {
    st.store.meta(&id).await?;
    Ok(Json(st.store.versions(&id).await?))
}

pub(super) async fn save_notes(
    State(st): State<AppState>,
    Path(id): Id,
    headers: HeaderMap,
    Json(body): Json<bodies::Notes>,
) -> ApiResult<Response> {
    let ver = st.store.save_notes(&id, &body.notes, if_match(&headers).as_deref()).await?;
    Ok(tagged(&ver, ok()))
}

pub(super) async fn save_chapter(
    State(st): State<AppState>,
    Path((id, ch)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<bodies::Content>,
) -> ApiResult<Response> {
    let ver = st.store.save_chapter(&id, &ch, &body.content, if_match(&headers).as_deref()).await?;
    Ok(tagged(&ver, ok()))
}

/// Delete a chapter, its prose and its art. `If-Match` is the outline's version.
pub(super) async fn delete_chapter(State(st): State<AppState>, Path((id, ch)): Path<(String, String)>, headers: HeaderMap) -> ApiResult {
    let (outline, versions, snapshot) = edit::delete_chapter(&st.store, &id, &ch, if_match(&headers).as_deref()).await?;
    Ok(Json(json!({ "outline": outline, "versions": versions, "snapshot": snapshot })))
}

/// Split a chapter at `{at}` (a UTF-16 offset); `If-Match` is the outline's
/// version. Returns the book, the new chapter's id and the snapshot.
pub(super) async fn split_chapter(
    State(st): State<AppState>,
    Path((id, ch)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<bodies::SplitAt>,
) -> ApiResult {
    let at = body.at.unwrap_or(0.0).max(0.0) as usize;
    let (created, snapshot) = edit::split_chapter(&st.store, &id, &ch, at, if_match(&headers).as_deref()).await?;
    Ok(Json(json!({ "book": st.store.get_book(&id).await?, "created": created, "snapshot": snapshot })))
}

/// Merge a chapter with the next; `If-Match` is the outline's version.
pub(super) async fn merge_next(State(st): State<AppState>, Path((id, ch)): Path<(String, String)>, headers: HeaderMap) -> ApiResult {
    let snapshot = edit::merge_next(&st.store, &id, &ch, if_match(&headers).as_deref()).await?;
    Ok(Json(json!({ "book": st.store.get_book(&id).await?, "snapshot": snapshot })))
}

pub(super) async fn milestones(State(st): State<AppState>, Path(id): Id) -> ApiResult {
    Ok(Json(json!({ "milestones": st.store.milestones(&id).await? })))
}

/// Mark the book as it is now: `{name}`.
pub(super) async fn add_milestone(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Milestone>) -> ApiResult {
    let name = clip(body.name.clone().trim(), 80);
    if name.is_empty() {
        return Err(Error::BadRequest("Give the milestone a name.".into()));
    }
    Ok(Json(json!({ "milestone": st.store.add_milestone(&id, &name).await? })))
}

pub(super) async fn remove_milestone(State(st): State<AppState>, Path((id, milestone)): Path<(String, String)>) -> ApiResult {
    st.store.remove_milestone(&id, &milestone).await?;
    Ok(Json(json!({ "ok": true })))
}

/// A chapter's kept drafts, newest first (without their text).
pub(super) async fn list_drafts(State(st): State<AppState>, Path((id, chapter_id)): Path<(String, String)>) -> ApiResult {
    Ok(Json(json!({ "drafts": st.store.drafts(&id, &chapter_id).await? })))
}

/// Keep the chapter's saved text as a draft now: `{label}` says why.
pub(super) async fn keep_draft(
    State(st): State<AppState>,
    Path((id, chapter_id)): Path<(String, String)>,
    Json(body): Json<bodies::Label>,
) -> ApiResult {
    let label = or(&body.label, "Kept").to_string();
    Ok(Json(json!({ "draft": st.store.keep_draft(&id, &chapter_id, &clip(&label, 80)).await? })))
}

/// One kept draft, with its text.
pub(super) async fn get_draft(State(st): State<AppState>, Path((id, chapter_id, draft)): Path<(String, String, String)>) -> ApiResult {
    Ok(Json(st.store.draft(&id, &chapter_id, &draft).await?))
}

/// Rename a character, place or rule everywhere: `{from, to, apply}`.
/// Without `apply`, a preview: the chapters that name it, with counts and a
/// sample, and the count elsewhere. With it, the change, undoable.
pub(super) async fn rename(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Rename>) -> ApiResult {
    Ok(Json(edit::rename(&st.store, &id, &body.from, &body.to, body.apply).await?))
}

/// Find and replace in the prose: a preview, or with `apply` the change
/// (undoable). `chapters` limits it to those chapters.
pub(super) async fn replace_text(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Replace>) -> ApiResult {
    let find = body.find.clone();
    let with = body.with.clone();
    let finder = crate::domain::rename::Finder::new(&find, &with, body.match_case, body.whole_words)
        .ok_or_else(|| Error::BadRequest("Give the text to find.".into()))?;
    let only = body.chapters.clone();
    let label = format!("Replace “{find}” with “{with}”");
    Ok(Json(edit::replace_text(&st.store, &id, &finder, only.as_deref(), body.apply, &label).await?))
}
