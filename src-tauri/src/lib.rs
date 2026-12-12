//! Sagaloom desktop: the shared core router, reached over Tauri IPC instead of
//! a TCP port. The webview's `transport.ts` sends the same method, path and
//! body it would send over HTTP, and `api_call` replays it through the router.
//! Book assets (art, uploaded fonts) are loaded by `<img>` and `@font-face`,
//! which can't use IPC, so they're served on the `sagaloom://` scheme.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, header};
use futures::StreamExt;
use http_body_util::BodyExt;
mod storage;

use sagaloom_core::model::lines::LineBuffer;
use sagaloom_core::{AppState, api};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tokio::task::AbortHandle;
use tower::ServiceExt;

struct Api {
    router: Router,
    /// Calls that can be cancelled, by the id the webview gave them.
    running: Mutex<HashMap<u32, AbortHandle>>,
}

/// One API call. The body comes from `body`, or from a file the user picks
/// when `pick` lists extensions. The response is returned inline, streamed
/// line by line to `on_line`, or saved where the user chooses when `save`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Call {
    id: Option<u32>,
    method: String,
    path: String,
    /// The JSON body, passed through without being re-encoded.
    body: Option<Box<RawValue>>,
    /// Sent as `If-Match`: the version a save is based on.
    if_match: Option<String>,
    #[serde(default)]
    pick: Vec<String>,
    #[serde(default)]
    save: bool,
    /// Forward the response to the channel line by line (NDJSON).
    #[serde(default)]
    stream: bool,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct IpcResponse {
    status: u16,
    /// The response, embedded as JSON (not a JSON string) when it is JSON, so
    /// the webview parses it once.
    body: Option<Box<RawValue>>,
    /// The user dismissed a file dialog, or the call was cancelled.
    cancelled: bool,
    /// The response's `ETag`: the new version of a saved file.
    etag: Option<String>,
    /// How many lines went to the channel. Channel messages can reach the
    /// webview after this response does (a large one is fetched on its own),
    /// so the webview waits for them all before the call is done.
    lines: u32,
}

impl IpcResponse {
    fn cancelled() -> Self {
        Self { cancelled: true, ..Default::default() }
    }

    fn new(status: u16, bytes: &[u8]) -> Self {
        let text = String::from_utf8_lossy(bytes).into_owned();
        let body = if text.is_empty() {
            None
        } else {
            // Non-JSON bodies (rare plain-text errors) travel as a JSON
            // string: the text itself, not the parser's complaint about it.
            let json = if serde_json::from_str::<&RawValue>(&text).is_ok() { text } else { serde_json::to_string(&text).unwrap() };
            RawValue::from_string(json).ok()
        };
        Self { status, body, ..Default::default() }
    }
}

/// The file name from `Content-Disposition: attachment; filename="..."`.
fn filename(res: &Response<Body>) -> Option<String> {
    let v = res.headers().get(header::CONTENT_DISPOSITION)?.to_str().ok()?;
    Some(v.split("filename=\"").nth(1)?.trim_end_matches('"').to_string())
}

/// Show a file dialog and wait for its answer.
async fn dialog_path(show: impl FnOnce(tokio::sync::oneshot::Sender<Option<FilePath>>)) -> Option<PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    show(tx);
    rx.await.ok().flatten()?.into_path().ok()
}

/// Percent-encode a query value.
fn encode_query(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// Whether `path` is a book asset's raw bytes: `/api/books/<id>/assets/<asset>/raw`.
fn is_asset_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    matches!(parts.as_slice(), ["", "api", "books", _, "assets", _, "raw"])
}

/// Serve a `sagaloom://` request (an asset GET) through the router.
async fn serve_asset(router: Router, req: tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    let refuse = |status: u16| tauri::http::Response::builder().status(status).body(Vec::new()).unwrap();
    let path = req.uri().path().to_string();
    if req.method() != Method::GET || !is_asset_path(&path) {
        return refuse(404);
    }
    let Ok(req) = Request::builder().uri(&path).body(Body::empty()) else { return refuse(400) };
    let Ok(res) = router.oneshot(req).await;
    let (parts, body) = res.into_parts();
    let bytes = body.collect().await.map(|b| b.to_bytes().to_vec()).unwrap_or_default();
    let mut out = tauri::http::Response::builder().status(parts.status.as_u16());
    for (k, v) in &parts.headers {
        out = out.header(k.as_str(), v.as_bytes());
    }
    out.body(bytes).unwrap_or_else(|_| refuse(500))
}

async fn run(app: AppHandle, router: Router, mut call: Call, on_line: Channel<String>) -> Result<IpcResponse, String> {
    if !call.path.starts_with("/api/") {
        return Err(format!("not an API path: {}", call.path));
    }
    let (body, content_type) = if call.pick.is_empty() {
        (call.body.map(|b| b.get().as_bytes().to_vec()).unwrap_or_default(), "application/json")
    } else {
        let exts: Vec<&str> = call.pick.iter().map(String::as_str).collect();
        let picked = dialog_path(|tx| app.dialog().file().add_filter("Sagaloom", &exts).pick_file(move |p| drop(tx.send(p)))).await;
        let Some(src) = picked else { return Ok(IpcResponse::cancelled()) };
        let bytes = tokio::fs::read(&src).await.map_err(|e| format!("could not read {}: {e}", src.display()))?;
        // The server goes by the file name for its type, as it does for a browser upload.
        let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let sep = if call.path.contains('?') { '&' } else { '?' };
        call.path = format!("{}{sep}name={}", call.path, encode_query(&name));
        (bytes, "application/octet-stream")
    };
    let method = Method::from_bytes(call.method.as_bytes()).map_err(|e| e.to_string())?;
    let mut req = Request::builder().method(method).uri(&call.path).header(header::CONTENT_TYPE, content_type);
    if let Some(v) = &call.if_match {
        req = req.header(header::IF_MATCH, v);
    }
    let req = req.body(Body::from(body)).map_err(|e| e.to_string())?;
    let Ok(res) = router.oneshot(req).await;
    let status = res.status().as_u16();
    let name = filename(&res);
    let etag = res.headers().get(header::ETAG).and_then(|v| v.to_str().ok()).map(str::to_string);
    let body = res.into_body();

    if status < 400 && call.stream {
        let mut lines = LineBuffer::default();
        let mut frames = body.into_data_stream();
        let mut sent = 0;
        while let Some(chunk) = frames.next().await {
            let chunk = chunk.map_err(|e| e.to_string())?;
            for line in lines.push(&chunk) {
                on_line.send(line).map_err(|e| e.to_string())?;
                sent += 1;
            }
        }
        if let Some(rest) = lines.finish() {
            on_line.send(rest).map_err(|e| e.to_string())?;
            sent += 1;
        }
        return Ok(IpcResponse { status, lines: sent, ..Default::default() });
    }
    let bytes = body.collect().await.map_err(|e| e.to_string())?.to_bytes();
    if status < 400 && call.save {
        let file_name = name.as_deref().unwrap_or("export");
        let chosen = dialog_path(|tx| app.dialog().file().set_file_name(file_name).save_file(move |p| drop(tx.send(p)))).await;
        let Some(dest) = chosen else { return Ok(IpcResponse::cancelled()) };
        tokio::fs::write(&dest, &bytes).await.map_err(|e| format!("could not write {}: {e}", dest.display()))?;
        return Ok(IpcResponse { status, ..Default::default() });
    }
    Ok(IpcResponse { etag, ..IpcResponse::new(status, &bytes) })
}

#[tauri::command]
async fn api_call(app: AppHandle, api: State<'_, Api>, call: Call, on_line: Channel<String>) -> Result<IpcResponse, String> {
    let id = call.id;
    let task = tokio::spawn(run(app, api.router.clone(), call, on_line));
    // Registered before anything is awaited, so a cancel can't arrive first.
    if let Some(id) = id {
        api.running.lock().unwrap().insert(id, task.abort_handle());
    }
    let out = task.await;
    if let Some(id) = id {
        api.running.lock().unwrap().remove(&id);
    }
    match out {
        Ok(r) => r,
        Err(e) if e.is_cancelled() => Ok(IpcResponse::cancelled()),
        Err(e) => Err(e.to_string()),
    }
}

/// Where the books and settings are, for the Settings dialog.
#[tauri::command]
fn storage_places(app: AppHandle) -> Result<storage::Places, String> {
    storage::places(&app).map_err(|e| e.to_string())
}

/// Pick a books folder and use it from a restart: moving the books there
/// (`carry`) or pointing at books already in it. False if the author
/// cancelled the picker.
#[tauri::command]
async fn choose_books_folder(app: AppHandle, carry: bool) -> Result<bool, String> {
    let title = if carry { "Move your books to" } else { "Use the books in" };
    let Some(folder) = dialog_path(|tx| app.dialog().file().set_title(title).pick_folder(move |p| drop(tx.send(p)))).await else {
        return Ok(false);
    };
    storage::use_books_folder(&app, &folder, carry)?;
    app.restart();
}

#[tauri::command]
fn api_cancel(api: State<'_, Api>, id: u32) {
    if let Some(h) = api.running.lock().unwrap().remove(&id) {
        h.abort();
    }
}

pub fn run_app() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("sagaloom", |ctx, req, responder| {
            let router = ctx.app_handle().state::<Api>().router.clone();
            tauri::async_runtime::spawn(async move { responder.respond(serve_asset(router, req).await) });
        })
        .setup(|app| {
            // Settings in the config folder, books in the data folder (or
            // wherever the author chose); see `storage`.
            let handle = app.handle();
            let config = storage::config(handle)?;
            let state = AppState::new(config);
            tauri::async_runtime::spawn(sagaloom_core::io::backup::keep(state.store.clone()));
            app.manage(Api { router: api::router(state), running: Mutex::default() });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api_call, api_cancel, storage_places, choose_books_folder])
        .run(tauri::generate_context!())
        .expect("error while running Sagaloom");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_text_error_keeps_its_words() {
        let r = IpcResponse::new(400, b"Failed to parse the request body as JSON");
        assert_eq!(r.body.unwrap().get(), "\"Failed to parse the request body as JSON\"");
        let r = IpcResponse::new(200, br#"{"ok":true}"#);
        assert_eq!(r.body.unwrap().get(), r#"{"ok":true}"#);
    }

    #[test]
    fn only_asset_bytes_are_served_on_the_scheme() {
        assert!(is_asset_path("/api/books/book-1/assets/a1.png/raw"));
        assert!(!is_asset_path("/api/books/book-1"));
        assert!(!is_asset_path("/api/settings"));
        assert!(!is_asset_path("/api/books/book-1/assets/a1.png/raw/x"));
    }

    #[test]
    fn query_values_are_encoded() {
        assert_eq!(encode_query("Quill Pen & Ink.woff2"), "Quill%20Pen%20%26%20Ink.woff2");
        assert_eq!(encode_query("é"), "%C3%A9");
    }
}
