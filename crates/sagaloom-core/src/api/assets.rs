//! Images and other files kept with a book.

use super::extract::{Json, Path, Query};
use super::{ApiResult, Id};
use crate::json::str_or;
use crate::store::{AssetKind, EXT_BY_MIME, NewAsset};
use crate::{AppState, Error, Result};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;

pub(super) async fn list_assets(State(st): State<AppState>, Path(id): Id) -> ApiResult {
    Ok(Json(json!({ "assets": st.store.list_assets(&id).await? })))
}

#[derive(Deserialize, Default)]
pub(super) struct AssetQuery {
    name: Option<String>,
    kind: Option<String>,
    w: Option<f64>,
    h: Option<f64>,
}

pub(super) async fn add_asset(
    State(st): State<AppState>,
    Path(id): Id,
    Query(q): Query<AssetQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult {
    non_empty(&body)?;
    let sent = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").split(';').next().unwrap_or("").trim();
    // A file picked in the desktop app arrives without a type; go by its name.
    let mime = match sent {
        "" | "application/octet-stream" => mime_for_name(q.name.as_deref().unwrap_or("")).unwrap_or(sent).to_string(),
        known => known.to_string(),
    };
    // Only types the app knows how to show, whatever the request claims:
    // a stored file is later served from the app's own origin.
    if !EXT_BY_MIME.iter().any(|(m, _)| *m == mime) {
        return Err(Error::BadRequest(format!("Unsupported file type: {mime}")));
    }
    let font = mime.starts_with("font/") || mime.starts_with("application/");
    if q.kind.as_deref().is_some_and(|k| (k == "font") != font) {
        return Err(Error::BadRequest(format!("Unsupported file type: {mime}")));
    }
    let kind = if font { AssetKind::Font } else { AssetKind::Image };
    let name = q.name.as_deref().unwrap_or("untitled");
    Ok(Json(st.store.add_asset(&id, NewAsset { name, kind, mime: &mime, bytes: &body, w: q.w, h: q.h }).await?))
}

/// The type a supported asset file name implies, from its extension.
pub(super) fn mime_for_name(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    let ext = if ext == "jpeg" { "jpg".to_string() } else { ext };
    EXT_BY_MIME.iter().find(|(_, e)| e[1..] == ext).map(|(m, _)| *m)
}

pub(super) fn non_empty(body: &Bytes) -> Result<()> {
    if body.is_empty() { Err(Error::BadRequest("No file body received.".into())) } else { Ok(()) }
}

pub(super) async fn asset_raw(State(st): State<AppState>, Path((id, asset)): Path<(String, String)>) -> Result<Response> {
    let (item, bytes) = st.store.get_asset(&id, &asset).await?.ok_or_else(|| Error::NotFound("not found".into()))?;
    // A book imported from a zip brings its own index: its types are checked
    // here too, and nothing it holds may run as a page.
    let stored = str_or(&item, "mime", "");
    let mime = EXT_BY_MIME.iter().find(|(m, _)| *m == stored).map_or("application/octet-stream", |(m, _)| *m);
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CONTENT_SECURITY_POLICY, "sandbox; default-src 'none'; style-src 'unsafe-inline'"),
        ],
        bytes,
    )
        .into_response())
}

pub(super) async fn delete_asset(State(st): State<AppState>, Path((id, asset)): Path<(String, String)>) -> Result<Response> {
    let ok = st.store.delete_asset(&id, &asset).await?;
    Ok((if ok { StatusCode::OK } else { StatusCode::NOT_FOUND }, Json(json!({ "ok": ok }))).into_response())
}
