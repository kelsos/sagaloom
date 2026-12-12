//! Bringing books in and sending them out: zip, EPUB and Word.

use super::assets::non_empty;
use super::extract::{Json, Path, Query};
use super::{ApiResult, Id};
use crate::domain::Meta;
use crate::json::{arr_ref, or, s};
use crate::store::Doc;
use crate::{AppState, Result, io::archive, io::docx, io::epub, io::manuscript};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};

/// A safe download name from a book title, shared by every export.
pub(super) fn file_stem(title: &str) -> String {
    let safe: String = title.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    or(safe.trim_matches('_'), "book").to_string()
}

pub(super) fn attachment(bytes: Vec<u8>, mime: &'static str, title: &str, ext: &str) -> Response {
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{}.{ext}\"", file_stem(title))).unwrap();
    let mut res = (StatusCode::OK, bytes).into_response();
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    res.headers_mut().insert(header::CONTENT_DISPOSITION, disposition);
    res
}

pub(super) async fn export_epub(State(st): State<AppState>, Path(id): Id) -> Result<Response> {
    let book = st.store.get_book(&id).await?;
    let title = s(&book["meta"], "title");
    Ok(attachment(epub::build(&st.store, book).await?, "application/epub+zip", &title, "epub"))
}

/// The manuscript in standard manuscript format, as a Word file.
pub(super) async fn export_docx(State(st): State<AppState>, Path(id): Id) -> Result<Response> {
    let book = st.store.get_book(&id).await?;
    let meta = Meta::read(&book["meta"]);
    let title = meta.title.clone();
    let unit = if meta.kind().has_acts { "Chapter" } else { "Spread" };
    let mime = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
    // Zipping a whole book is blocking work.
    let bytes = tokio::task::spawn_blocking(move || docx::build(&book, unit)).await??;
    Ok(attachment(bytes, mime, &title, "docx"))
}

/// The book folder as a zip, for Import on another computer.
pub(super) async fn export_zip(State(st): State<AppState>, Path(id): Id) -> Result<Response> {
    let title = st.store.meta(&id).await?.title;
    Ok(attachment(archive::export_book(&st.store, &id).await?, "application/zip", &title, "sagaloom.zip"))
}

#[derive(Deserialize)]
pub(super) struct ImportQuery {
    name: Option<String>,
}

/// Import one or more books from a zip, or a manuscript written elsewhere
/// (Word, Markdown or plain text) as a new book, split into chapters.
pub(super) async fn import(State(st): State<AppState>, Query(q): Query<ImportQuery>, body: Bytes) -> ApiResult {
    non_empty(&body)?;
    let name = q.name.unwrap_or_default();
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    if !manuscript::EXTENSIONS.contains(&ext.as_str()) {
        return Ok(Json(json!({ "books": archive::import(&st.store, body).await? })));
    }
    // Unzipping and splitting a manuscript is blocking work.
    let m = tokio::task::spawn_blocking(move || manuscript::read(&name, &body)).await??;
    let meta = st.store.create_book(&json!({ "title": m.title, "author": m.author, "kind": "novel" })).await?;
    let id = s(&meta, "id");
    let chapters: Vec<Value> = m.chapters.iter().map(|(title, _)| json!({ "title": title })).collect();
    let (outline, _) = st.store.save_doc(&id, Doc::Outline, json!({ "chapters": chapters }), None).await?;
    for (c, (_, text)) in arr_ref(&outline, "chapters").iter().zip(&m.chapters) {
        st.store.save_chapter(&id, &s(c, "id"), text, None).await?;
    }
    Ok(Json(json!({ "books": [st.store.meta(&id).await?], "chapters": m.chapters.len() })))
}
