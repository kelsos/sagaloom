//! End-to-end tests through the real router, with a stand-in Ollama that
//! records what Sagaloom actually sends to the model.

use std::io::{Cursor, Read, Write};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use sagaloom_core::{AppState, Config, HostMode, api, model::providers};
use serde_json::{Value, json};
use tower::ServiceExt;

struct Harness {
    app: Router,
    _dir: tempfile::TempDir,
    books: std::path::PathBuf,
}

fn harness(ollama: Option<String>) -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let mut config = Config::from_data_dir(dir.path(), HostMode::Server);
    config.ollama_env = ollama;
    let books = config.books_dir.clone();
    Harness { app: api::router(AppState::new(config)), _dir: dir, books }
}

async fn raw(app: &Router, method: &str, path: &str, body: Body) -> (StatusCode, Vec<u8>) {
    let req = Request::builder().method(method).uri(path).header("content-type", "application/json").body(body).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    (status, res.into_body().collect().await.unwrap().to_bytes().to_vec())
}

async fn call(app: &Router, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Vec<u8>) {
    let body = body.map_or_else(Body::empty, |v| Body::from(serde_json::to_vec(&v).unwrap()));
    raw(app, method, path, body).await
}

async fn json_call(app: &Router, method: &str, path: &str, body: Option<Value>) -> Value {
    let (status, bytes) = call(app, method, path, body).await;
    assert!(status.is_success(), "{method} {path} -> {status}: {}", String::from_utf8_lossy(&bytes));
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn a_malformed_request_is_answered_like_any_other_error() {
    let h = harness(None);
    for (method, path, body) in
        [("POST", "/api/books", Body::from("{\"title\": \"Little Women\"")), ("GET", "/api/wiki/search", Body::empty())]
    {
        let (status, bytes) = raw(&h.app, method, path, body).await;
        assert!(status.is_client_error(), "{method} {path} -> {status}");
        let v: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| panic!("{method} {path}: {}", String::from_utf8_lossy(&bytes)));
        assert_eq!(v["code"], "bad_request", "{v}");
        assert!(!v["error"].as_str().unwrap().is_empty());
    }
}

/// The lines of a streamed job (build, refine): its stages, and its result
/// or error from the last line.
async fn job(app: &Router, path: &str, body: Value) -> (Vec<String>, Result<Value, Value>) {
    let (status, bytes) = call(app, "POST", path, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{path}: {}", String::from_utf8_lossy(&bytes));
    let lines: Vec<Value> = String::from_utf8(bytes).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let stages = lines.iter().filter_map(|l| l["stage"].as_str().map(String::from)).collect();
    let last = lines.last().cloned().unwrap();
    assert_eq!(last["done"], true, "the last line closes the job");
    (stages, if last.get("error").is_some() { Err(last) } else { Ok(last["result"].clone()) })
}

#[tokio::test]
async fn book_lifecycle_and_format() {
    let h = harness(None);
    let meta = json_call(&h.app, "POST", "/api/books", Some(json!({ "title": "An Old-Fashioned Girl", "premise": "maps" }))).await;
    let id = meta["id"].as_str().unwrap().to_string();
    assert_eq!(meta["formatVersion"], 1);

    let outline = json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/outline"),
        Some(json!({
            "chapters": [{ "title": "One", "summary": "s", "beats": ["b"], "custom": 7 }]
        })),
    )
    .await;
    let ch = outline["chapters"][0]["id"].as_str().unwrap().to_string();
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": "It was **dark**.\n\nThen light." })))
        .await;

    // One folder per book.
    let dir = h.books.join(&id);
    for f in ["book.json", "bible.json", "outline.json", "plan.json", "notes.md", &format!("chapters/{ch}.md")] {
        assert!(dir.join(f).exists(), "missing {f}");
    }

    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    assert_eq!(book["outline"]["chapters"][0]["content"], "It was **dark**.\n\nThen light.");
    assert_eq!(book["outline"]["chapters"][0]["custom"], 7, "unknown fields survive");

    // Path traversal is refused.
    let (st, _) = call(&h.app, "PUT", &format!("/api/books/{id}/chapters/..%2F..%2Fx"), Some(json!({ "content": "x" }))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // EPUB: mimetype first and stored, chapter present.
    let (st, epub) = call(&h.app, "GET", &format!("/api/books/{id}/export.epub"), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(&epub[30..38], b"mimetype");
    let mut z = zip::ZipArchive::new(Cursor::new(epub)).unwrap();
    let mut chap = String::new();
    z.by_name("OEBPS/chap-1.xhtml").unwrap().read_to_string(&mut chap).unwrap();
    assert!(chap.contains("<strong>dark</strong>"));
    assert!(chap.contains("Chapter One"));

    // Export, then import back: the id is taken, so it gets a new one.
    let (_, zipped) = call(&h.app, "GET", &format!("/api/books/{id}/export.zip"), None).await;
    let (st, body) = raw(&h.app, "POST", "/api/import", Body::from(zipped)).await;
    assert_eq!(st, StatusCode::OK);
    let imported: Value = serde_json::from_slice(&body).unwrap();
    let new_id = imported["books"][0]["id"].as_str().unwrap();
    assert_ne!(new_id, id);
    let copy = json_call(&h.app, "GET", &format!("/api/books/{new_id}"), None).await;
    assert_eq!(copy["outline"]["chapters"][0]["content"], "It was **dark**.\n\nThen light.");
}

/// A books/ folder from before format versions, zipped: no formatVersion, missing plan.json,
/// chapters without the newer fields.
/// A save based on `version`: its status, `ETag` (unquoted) and JSON body.
async fn save_on(app: &Router, method: &str, path: &str, version: &str, body: Value) -> (StatusCode, String, Value) {
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .header("if-match", format!("\"{version}\""))
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let etag = res.headers().get("etag").map(|v| v.to_str().unwrap().trim_matches('"').to_string()).unwrap_or_default();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, etag, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// Two editors open the same book; the second to save is told what changed
/// instead of overwriting it, and can then overwrite on purpose.
#[tokio::test]
async fn saves_refuse_to_overwrite_changes_made_elsewhere() {
    let h = harness(None);
    let (id, ch) = seeded(&h).await;
    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    let v = &book["versions"];
    let chapter_key = format!("chapters/{ch}");
    for key in ["bible", "outline", "plan", "design", "art", "notes", chapter_key.as_str()] {
        assert_eq!(v[key].as_str().map(str::len), Some(16), "{key} has a version");
    }
    let chapter_path = format!("/api/books/{id}/chapters/{ch}");
    let base = v[&chapter_key].as_str().unwrap();

    // Tab A saves on top of what it loaded.
    let (st, a, _) = save_on(&h.app, "PUT", &chapter_path, base, json!({ "content": "A's words." })).await;
    assert_eq!(st, StatusCode::OK);
    assert_ne!(a, base);
    let now = json_call(&h.app, "GET", &format!("/api/books/{id}/versions"), None).await;
    assert_eq!(now[&chapter_key], a.as_str());

    // Tab B still has the old version: refused, with A's text to compare.
    let (st, _, err) = save_on(&h.app, "PUT", &chapter_path, base, json!({ "content": "B's words." })).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(err["code"], "conflict");
    assert_eq!(err["current"], "A's words.");
    assert_eq!(err["version"], a.as_str());
    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    assert_eq!(book["outline"]["chapters"][0]["content"], "A's words.");

    // B chooses to keep theirs: saving on A's version goes through.
    let (st, _, _) = save_on(&h.app, "PUT", &chapter_path, &a, json!({ "content": "B's words." })).await;
    assert_eq!(st, StatusCode::OK);

    // Documents and notes behave the same, and a stale PATCH is refused too.
    let bible_path = format!("/api/books/{id}/bible");
    let (st, b1, saved) = save_on(&h.app, "PATCH", &bible_path, v["bible"].as_str().unwrap(), json!({ "tone": "Wry" })).await;
    assert_eq!((st, saved["tone"].as_str()), (StatusCode::OK, Some("Wry")));
    let (st, _, err) = save_on(&h.app, "PUT", &bible_path, v["bible"].as_str().unwrap(), json!({ "tone": "Grim" })).await;
    assert_eq!((st, err["current"]["tone"].as_str()), (StatusCode::CONFLICT, Some("Wry")));
    assert_eq!(err["version"], b1.as_str());
    let notes_path = format!("/api/books/{id}/notes");
    let (st, n1, _) = save_on(&h.app, "PUT", &notes_path, v["notes"].as_str().unwrap(), json!({ "notes": "one" })).await;
    assert_eq!(st, StatusCode::OK);
    let (st, _, err) = save_on(&h.app, "PUT", &notes_path, v["notes"].as_str().unwrap(), json!({ "notes": "two" })).await;
    assert_eq!((st, err["current"].as_str()), (StatusCode::CONFLICT, Some("one")));
    assert_eq!(n1, json_call(&h.app, "GET", &format!("/api/books/{id}/versions"), None).await["notes"]);

    // Without If-Match a save goes through as before.
    let (st, _) = call(&h.app, "PUT", &chapter_path, Some(json!({ "content": "C" }))).await;
    assert_eq!(st, StatusCode::OK);
}

/// A chapter's summary and beats can be re-read from its prose; the
/// proposal isn't stored until the author accepts it.
#[tokio::test]
async fn chapter_plans_are_read_from_the_prose() {
    let answer = json!({ "summary": "Jo waits; the door opens.", "beats": ["She waits", " ", "The door creaks open"] });
    let (host, seen) = fake_ollama(vec![answer]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let out = json_call(&h.app, "POST", &format!("/api/books/{id}/chapters/{ch}/plan"), Some(json!({ "model": "fake:1b" }))).await;
    assert_eq!(out["summary"], "Jo waits; the door opens.");
    assert_eq!(out["beats"], json!(["She waits", "The door creaks open"]), "blank beats dropped");
    assert_eq!(out["words"], 7);
    let prompt = seen.lock().unwrap()[0]["messages"][1]["content"].as_str().unwrap().to_string();
    assert!(prompt.contains("- the roof leaks"), "the old plan is shown");
    assert!(prompt.contains("The door 😀 creaked open."), "the saved prose is read");
    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    assert!(book["outline"]["chapters"][0].get("summary").is_none_or(|s| s != "Jo waits; the door opens."), "nothing stored");

    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": "" }))).await;
    let (st, _) = call(&h.app, "POST", &format!("/api/books/{id}/chapters/{ch}/plan"), Some(json!({ "model": "fake:1b" }))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let pic = json_call(&h.app, "POST", "/api/books", Some(json!({ "title": "Peter", "kind": "picture" }))).await;
    let pid = pic["id"].as_str().unwrap();
    let (st, _) = call(&h.app, "POST", &format!("/api/books/{pid}/chapters/{ch}/plan"), Some(json!({ "model": "fake:1b" }))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

/// A structural change can be undone: the outline goes back, and anything
/// else it touched goes back unless it has been edited since.
#[tokio::test]
async fn structural_changes_can_be_restored() {
    let h = harness(None);
    let (id, ch) = seeded(&h).await;
    json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/outline"),
        Some(json!({ "chapters": [{ "id": ch, "title": "Storm" }, { "title": "Calm" }] })),
    )
    .await;
    let placement = json!({ "id": "p1", "assetId": "a1", "chapterId": ch });
    json_call(&h.app, "PUT", &format!("/api/books/{id}/art"), Some(json!({ "placements": [placement] }))).await;
    let deleted = json_call(&h.app, "DELETE", &format!("/api/books/{id}/chapters/{ch}"), None).await;
    let snap = deleted["snapshot"].as_str().unwrap();

    let history = json_call(&h.app, "GET", &format!("/api/books/{id}/history"), None).await;
    assert_eq!(history["history"][0]["label"], "Delete “Storm”");
    assert_eq!(history["history"][0]["chapters"], 2);

    // The art is edited after the delete; the restore leaves that edit alone.
    json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/art"),
        Some(json!({ "placements": [{ "id": "p2", "assetId": "a2", "chapterId": "x" }] })),
    )
    .await;
    let base = json_call(&h.app, "GET", &format!("/api/books/{id}/versions"), None).await["outline"].as_str().unwrap().to_string();
    let (st, _, out) = save_on(&h.app, "POST", &format!("/api/books/{id}/history/{snap}/restore"), &base, json!({})).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(out["kept"], json!(["art"]));
    let book = &out["book"];
    assert_eq!(book["outline"]["chapters"][0]["title"], "Storm");
    assert_eq!(book["outline"]["chapters"][0]["content"], "She waited. The door 😀 creaked open.", "the prose came back");
    assert_eq!(book["art"]["placements"][0]["id"], "p2");

    // The restore is itself in the history, newest first, and can be undone.
    let history = json_call(&h.app, "GET", &format!("/api/books/{id}/history"), None).await;
    assert_eq!(history["history"][0]["label"], "Before restoring: Delete “Storm”");
    assert_eq!(history["history"][0]["id"], out["snapshot"]);

    // A restore on an outline that moved on is refused like any stale save.
    let (st, _, _) = save_on(&h.app, "POST", &format!("/api/books/{id}/history/{snap}/restore"), &base, json!({})).await;
    assert_eq!(st, StatusCode::CONFLICT);

    // History stays out of an export.
    let (_, zip) = call(&h.app, "GET", &format!("/api/books/{id}/export.zip"), None).await;
    let names: Vec<String> = zip::ZipArchive::new(Cursor::new(zip)).unwrap().file_names().map(|n| n.unwrap().to_string()).collect();
    assert!(names.iter().all(|n| !n.contains("/history/")), "{names:?}");
    assert!(h.books.join(&id).join("history").is_dir());
}

/// A chapter splits at the cursor and merges with the next, text, plans and
/// pictures included.
#[tokio::test]
async fn chapters_split_and_merge() {
    let h = harness(None);
    let (id, ch) = seeded(&h).await;
    json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/outline"),
        Some(json!({ "chapters": [{ "id": ch, "title": "Storm", "summary": "Rain.", "beats": ["wind"] }, { "title": "Calm" }] })),
    )
    .await;
    let text = "One 😀 two.\n\nThree four.\n\nFive six.";
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": text }))).await;
    json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/art"),
        Some(json!({ "placements": [{ "id": "p1", "assetId": "a", "chapterId": ch, "para": 2 }] })),
    )
    .await;

    // Split before "Three": UTF-16 offset 13 (the emoji is two units).
    let out = json_call(&h.app, "POST", &format!("/api/books/{id}/chapters/{ch}/split"), Some(json!({ "at": 13 }))).await;
    let created = out["created"].as_str().unwrap();
    let chapters = out["book"]["outline"]["chapters"].as_array().unwrap();
    assert_eq!(chapters.iter().map(|c| c["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Storm", "Storm (continued)", "Calm"]);
    assert_eq!(chapters[0]["content"], "One 😀 two.");
    assert_eq!(chapters[1]["content"], "Three four.\n\nFive six.");
    assert_eq!(chapters[1]["id"], created);
    assert_eq!(out["book"]["art"]["placements"][0]["chapterId"], created, "the picture went with its paragraph");
    assert_eq!(out["book"]["art"]["placements"][0]["para"], 1.0);
    let (st, _) = call(&h.app, "POST", &format!("/api/books/{id}/chapters/{ch}/split"), Some(json!({ "at": 0 }))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "nothing before the cursor");

    // Merge them back.
    let out = json_call(&h.app, "POST", &format!("/api/books/{id}/chapters/{ch}/merge-next"), None).await;
    let chapters = out["book"]["outline"]["chapters"].as_array().unwrap();
    assert_eq!(chapters.len(), 2);
    assert_eq!(chapters[0]["content"], text);
    assert_eq!(chapters[0]["summary"], "Rain.");
    assert_eq!(
        out["book"]["art"]["placements"][0],
        json!({ "id": "p1", "assetId": "a", "chapterId": ch, "para": 2.0, "side": "right", "width": 42.0, "shape": "rect", "gap": 0.8, "radius": 0.0, "rotate": 0.0, "caption": "", "frame": false })
    );
    assert!(!h.books.join(&id).join("chapters").join(format!("{created}.md")).exists());
    let history = json_call(&h.app, "GET", &format!("/api/books/{id}/history"), None).await;
    assert_eq!(history["history"][0]["label"], "Merge “Storm” and “Storm (continued)”");
    assert_eq!(history["history"][1]["label"], "Split “Storm”");

    let last = chapters[1]["id"].as_str().unwrap();
    let (st, _) = call(&h.app, "POST", &format!("/api/books/{id}/chapters/{last}/merge-next"), None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "nothing after the last chapter");
}

/// Deleting a chapter takes its prose and art with it, and is refused if the
/// outline changed since the author last saw it.
#[tokio::test]
async fn chapters_can_be_deleted() {
    let h = harness(None);
    let (id, ch) = seeded(&h).await;
    json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/outline"),
        Some(json!({ "chapters": [{ "id": ch, "title": "Storm" }, { "title": "Calm" }] })),
    )
    .await;
    json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/art"),
        Some(json!({ "placements": [{ "id": "p1", "assetId": "a1", "chapterId": ch }, { "id": "p2", "assetId": "a1", "chapterId": "other" }] })),
    )
    .await;
    let file = h.books.join(&id).join("chapters").join(format!("{ch}.md"));
    assert!(file.exists());
    let path = format!("/api/books/{id}/chapters/{ch}");

    let (st, _, err) = save_on(&h.app, "DELETE", &path, "0000000000000000", json!({})).await;
    assert_eq!((st, err["code"].as_str()), (StatusCode::CONFLICT, Some("conflict")));
    assert!(file.exists(), "nothing deleted on a conflict");

    let base = json_call(&h.app, "GET", &format!("/api/books/{id}/versions"), None).await["outline"].as_str().unwrap().to_string();
    let (st, _, out) = save_on(&h.app, "DELETE", &path, &base, json!({})).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(out["outline"]["chapters"].as_array().unwrap().len(), 1);
    assert_eq!(out["outline"]["chapters"][0]["title"], "Calm");
    assert!(!file.exists());
    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    assert_eq!(book["art"]["placements"].as_array().unwrap().len(), 1, "its art goes with it");
    assert_eq!(book["versions"]["outline"], out["versions"]["outline"]);
    assert!(book["versions"].get(format!("chapters/{ch}")).is_none());

    let (st, _) = call(&h.app, "DELETE", &path, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_manuscript_becomes_a_book_split_into_chapters() {
    let h = harness(None);
    let md = "# The Low Light\n\nBy Anne March\n\n## Chapter 1: Salt\n\nJo lit the lamp.\n\n## Chapter 2: Ice\n\nThe sea froze.\n";
    let (status, bytes) = raw(&h.app, "POST", "/api/import?name=low-light.md", Body::from(md)).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&bytes));
    let out: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(out["chapters"], 2);
    let id = out["books"][0]["id"].as_str().unwrap();
    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    assert_eq!(book["meta"]["title"], "The Low Light");
    assert_eq!(book["meta"]["author"], "Anne March");
    let chapters = book["outline"]["chapters"].as_array().unwrap();
    assert_eq!(chapters.iter().map(|c| c["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Salt", "Ice"]);
    assert_eq!(chapters[1]["content"], "The sea froze.");
    // Something that isn't a manuscript is refused, not made into a book.
    let (status, _) = raw(&h.app, "POST", "/api/import?name=empty.txt", Body::from("\n\n")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let books = json_call(&h.app, "GET", "/api/books", None).await;
    assert_eq!(books["books"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn changed_books_are_backed_up_and_old_backups_pruned() {
    let h = harness(None);
    let (id, ch) = seeded(&h).await;
    let (status, _) = call(&h.app, "POST", "/api/backup", Some(json!({}))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "no folder chosen");
    let folder = tempfile::tempdir().unwrap();
    let settings = json_call(&h.app, "GET", "/api/settings", None).await;
    let mut next = settings.clone();
    next["backup"] = json!({ "folder": folder.path().to_string_lossy(), "keep": 1, "everyHours": 24 });
    json_call(&h.app, "PUT", "/api/settings", Some(next)).await;

    let first = json_call(&h.app, "POST", "/api/backup", Some(json!({}))).await;
    assert_eq!(first["written"].as_array().unwrap().len(), 1);
    let again = json_call(&h.app, "POST", "/api/backup", Some(json!({}))).await;
    assert_eq!(again["written"], json!([]), "unchanged since");

    std::thread::sleep(std::time::Duration::from_millis(1100));
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": "Changed." }))).await;
    let changed = json_call(&h.app, "POST", "/api/backup", Some(json!({}))).await;
    let file = changed["written"][0]["file"].as_str().unwrap();
    let dir = std::path::Path::new(file).parent().unwrap();
    let zips: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).collect();
    assert_eq!(zips.len(), 1, "keep 1");
    // The backup is an export: it imports as a book.
    let (status, _) = raw(&h.app, "POST", "/api/import?name=b.zip", Body::from(std::fs::read(file).unwrap())).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn words_added_each_day_are_logged() {
    let h = harness(None);
    let (id, ch) = seeded(&h).await;
    let start = json_call(&h.app, "GET", "/api/writing-log", None).await["today"].as_u64().unwrap();
    assert_eq!(start, 7, "the seeded chapter's words (the emoji counts)");
    let save = |content: &'static str| json!({ "content": content });
    json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/chapters/{ch}"),
        Some(save("She waited. The door creaked open. Then rain, and more rain.")),
    )
    .await;
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(save("She waited."))).await;
    let log = json_call(&h.app, "GET", "/api/writing-log", None).await;
    assert_eq!(log["today"], 11, "four more added; cutting words doesn't take them off");
    assert_eq!(log["days"].as_array().unwrap().len(), 30);
    assert_eq!(log["days"][29]["words"], 11);
    assert_eq!(log["streak"], 1);
}

#[tokio::test]
async fn deleted_books_wait_in_the_trash() {
    let h = harness(None);
    let (id, _) = seeded(&h).await;
    json_call(&h.app, "DELETE", &format!("/api/books/{id}"), None).await;
    assert_eq!(json_call(&h.app, "GET", "/api/books", None).await["books"], json!([]));
    let trash = json_call(&h.app, "GET", "/api/trash", None).await;
    assert_eq!(trash["books"][0]["title"], "T");
    assert_eq!(trash["books"][0]["chapterCount"], 1);
    let tid = trash["books"][0]["trashId"].as_str().unwrap().to_string();
    let back = json_call(&h.app, "POST", &format!("/api/trash/{tid}/restore"), Some(json!({}))).await;
    assert_eq!(back["id"], id.as_str(), "its own id, being free");
    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    assert_eq!(book["outline"]["chapters"][0]["content"], "She waited. The door 😀 creaked open.");

    // Deleted again, and its id taken meanwhile: it comes back as a new book.
    json_call(&h.app, "DELETE", &format!("/api/books/{id}"), None).await;
    std::fs::create_dir_all(h.books.join(&id)).unwrap();
    let tid = json_call(&h.app, "GET", "/api/trash", None).await["books"][0]["trashId"].as_str().unwrap().to_string();
    let back = json_call(&h.app, "POST", &format!("/api/trash/{tid}/restore"), Some(json!({}))).await;
    let new = back["id"].as_str().unwrap();
    assert_ne!(new, id);
    assert_eq!(json_call(&h.app, "GET", &format!("/api/books/{new}"), None).await["meta"]["id"], new);

    // And gone for good.
    json_call(&h.app, "DELETE", &format!("/api/books/{new}"), None).await;
    let tid = json_call(&h.app, "GET", "/api/trash", None).await["books"][0]["trashId"].as_str().unwrap().to_string();
    json_call(&h.app, "DELETE", &format!("/api/trash/{tid}"), None).await;
    assert_eq!(json_call(&h.app, "GET", "/api/trash", None).await["books"], json!([]));
    let (status, _) = call(&h.app, "POST", "/api/trash/..~1/restore", Some(json!({}))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn find_and_replace_in_the_prose_can_be_undone() {
    let h = harness(None);
    let (id, ch) = seeded(&h).await;
    let body = |apply: bool| json!({ "find": "the door", "with": "the gate", "wholeWords": true, "apply": apply });
    let preview = json_call(&h.app, "POST", &format!("/api/books/{id}/replace"), Some(body(false))).await;
    assert_eq!(preview["total"], 1);
    assert_eq!(preview["chapters"][0]["samples"][0], "She waited. The door 😀 creaked open.");
    let done = json_call(&h.app, "POST", &format!("/api/books/{id}/replace"), Some(body(true))).await;
    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    assert_eq!(book["outline"]["chapters"][0]["content"], "She waited. The gate 😀 creaked open.", "the case of what it replaces");
    let snapshot = done["snapshot"].as_str().unwrap();
    json_call(&h.app, "POST", &format!("/api/books/{id}/history/{snapshot}/restore"), Some(json!({}))).await;
    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    assert_eq!(book["outline"]["chapters"][0]["content"], "She waited. The door 😀 creaked open.");
    let only_other = json!({ "find": "door", "with": "x", "chapters": ["not-this-one"], "apply": true });
    let none = json_call(&h.app, "POST", &format!("/api/books/{id}/replace"), Some(only_other)).await;
    assert_eq!(none["total"], 0, "{ch} wasn't asked for");
}

#[tokio::test]
async fn imports_and_migrates_unversioned_books() {
    let h = harness(None);
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for (name, body) in [
        ("books/book-old-aaaaa/book.json", r#"{"id":"book-old-aaaaa","title":"Old","pov":"First","tense":"Past"}"#),
        ("books/book-old-aaaaa/outline.json", r#"{"chapters":[{"id":"ch-1","title":"Start"}]}"#),
        ("books/book-old-aaaaa/chapters/ch-1.md", "Once."),
        ("books/book-pic-bbbbb/book.json", r#"{"id":"book-pic-bbbbb","title":"Peter","kind":"picture"}"#),
        ("books/book-pic-bbbbb/../../escape.txt", "nope"),
    ] {
        z.start_file(name, o).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    let bytes = z.finish().unwrap().into_inner();
    let (st, _) = raw(&h.app, "POST", "/api/import", Body::from(bytes)).await;
    assert_eq!(st, StatusCode::OK);

    let book = json_call(&h.app, "GET", "/api/books/book-old-aaaaa", None).await;
    assert_eq!(book["meta"]["formatVersion"], 1);
    assert_eq!(book["meta"]["kind"], "novel");
    assert_eq!(book["outline"]["acts"].as_array().unwrap().len(), 4);
    assert_eq!(book["outline"]["chapters"][0]["actId"], "act-1");
    assert_eq!(book["outline"]["chapters"][0]["content"], "Once.");
    assert_eq!(book["plan"]["messages"], json!([]));
    assert!(h.books.join("book-old-aaaaa/plan.json").exists());
    assert!(!h.books.parent().unwrap().join("escape.txt").exists());

    let list = json_call(&h.app, "GET", "/api/books", None).await;
    assert_eq!(list["books"].as_array().unwrap().len(), 2);
}

/// A stand-in Ollama that records every /api/chat body and answers from a
/// script.
async fn fake_ollama(replies: Vec<Value>) -> (String, Arc<Mutex<Vec<Value>>>) {
    use axum::routing::{get, post};
    let seen = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(replies));
    let seen2 = seen.clone();
    let app = Router::new()
        .route("/api/tags", get(|| async { axum::Json(json!({ "models": [{ "name": "fake:1b", "details": {} }] })) }))
        .route(
            "/api/pull",
            post(|axum::Json(body): axum::Json<Value>| async move {
                if body["model"] == "nope:1b" {
                    // Without a newline at the end, as a server may send it.
                    return "{\"error\":\"pull model manifest: file does not exist\"}".to_string();
                }
                [
                    json!({ "status": "pulling manifest" }),
                    json!({ "status": "pulling 6a0746a1ec1a", "total": 4_000_000_000u64, "completed": 1_000_000_000u64 }),
                    json!({ "status": "pulling 6a0746a1ec1a", "total": 4_000_000_000u64, "completed": 4_000_000_000u64 }),
                    json!({ "status": "success" }),
                ]
                .iter()
                .map(|l| format!("{l}\n"))
                .collect::<String>()
            }),
        )
        .route(
            "/api/chat",
            post(move |axum::Json(body): axum::Json<Value>| {
                let seen = seen2.clone();
                let replies = replies.clone();
                async move {
                    let stream = body["stream"].as_bool().unwrap_or(false);
                    let structured = body.get("format").is_some();
                    seen.lock().unwrap().push(body);
                    if stream && !structured {
                        let lines =
                            "{\"message\":{\"content\":\"Rain \"},\"done\":false}\n{\"message\":{\"content\":\"fell.\"},\"done\":true}\n";
                        return (StatusCode::OK, lines.to_string());
                    }
                    let next = replies.lock().unwrap().remove(0);
                    // `{"ollama": ...}` is sent as the whole response, for done_reason and friends;
                    // `{"fail": ...}` is Ollama's 500 with that error.
                    let mut answer = match (next.get("ollama"), next.get("fail")) {
                        (Some(raw), _) => raw.clone(),
                        (_, Some(e)) => return (StatusCode::INTERNAL_SERVER_ERROR, json!({ "error": e }).to_string()),
                        _ => json!({ "message": { "role": "assistant", "content": next.to_string() } }),
                    };
                    if !stream {
                        return (StatusCode::OK, answer.to_string());
                    }
                    // Streamed, as structured answers are asked for: the text, then the last line.
                    let text = answer["message"].take();
                    answer["done"] = json!(true);
                    (StatusCode::OK, format!("{}\n{answer}\n", json!({ "message": text, "done": false })))
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}"), seen)
}

/// A book with one chapter, saved through the API, for the model tests.
async fn seeded(h: &Harness) -> (String, String) {
    let meta =
        json_call(&h.app, "POST", "/api/books", Some(json!({ "title": "T", "pov": "First person", "tense": "Present", "premise": "p" })))
            .await;
    let id = meta["id"].as_str().unwrap().to_string();
    let outline = json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/outline"),
        Some(json!({
            "chapters": [{ "title": "Storm", "beats": ["the roof leaks"] }]
        })),
    )
    .await;
    let ch = outline["chapters"][0]["id"].as_str().unwrap().to_string();
    json_call(&h.app, "PATCH", &format!("/api/books/{id}/bible"), Some(json!({ "runningSummary": "Jo fled the club." }))).await;
    json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/chapters/{ch}"),
        Some(json!({ "content": "She waited. The door 😀 creaked open." })),
    )
    .await;
    (id, ch)
}

/// A long chapter is recapped a stretch at a time; a stretch already
/// recapped isn't read again, and writing late in the chapter is told what
/// happened before the prose it's sent.
#[tokio::test]
async fn an_answer_that_cant_be_read_is_an_error_not_an_empty_one() {
    let prose = json!({ "ollama": { "message": { "role": "assistant", "content": "Sorry, I can't recap that." } } });
    let (host, _) = fake_ollama(vec![prose]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": "Jo climbed to the garret." }))).await;
    let (st, body) = call(&h.app, "POST", &format!("/api/books/{id}/summary"), Some(json!({ "model": "fake:1b", "chapterId": ch }))).await;
    assert_eq!(st, StatusCode::BAD_GATEWAY);
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["code"], "upstream");
    assert!(body["error"].as_str().unwrap().starts_with("Couldn't read the model's answer"), "{body}");
}

#[tokio::test]
async fn a_long_chapter_keeps_its_stretch_recaps() {
    let recap = |s: &str| json!({ "summary": s });
    let (host, seen) =
        fake_ollama(vec![recap("Jo climbs to the garret."), recap("Meg calls her down."), recap("Beth plays for them.")]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let para = |who: &str, n: usize| format!("{who} {}", (0..600).map(|i| format!("w{n}x{i}")).collect::<Vec<_>>().join(" "));
    let chapter_path = format!("/api/books/{id}/chapters/{ch}");
    let fold_path = format!("/api/books/{id}/summary");
    let fold = || json_call(&h.app, "POST", &fold_path, Some(json!({ "model": "fake:1b", "chapterId": ch })));

    let first: Vec<String> = (0..4).map(|n| para(if n < 2 { "Jo" } else { "Meg" }, n)).collect();
    json_call(&h.app, "PUT", &chapter_path, Some(json!({ "content": first.join("\n\n") }))).await;
    let out = fold().await;
    assert_eq!(out["recap"], "Jo climbs to the garret. Meg calls her down.");
    assert_eq!(seen.lock().unwrap().len(), 2, "two stretches, one call each");

    let mut longer = first.clone();
    longer.extend((4..6).map(|n| para("Beth", n)));
    json_call(&h.app, "PUT", &chapter_path, Some(json!({ "content": longer.join("\n\n") }))).await;
    let out = fold().await;
    assert_eq!(out["recap"], "Jo climbs to the garret. Meg calls her down. Beth plays for them.");
    assert_eq!(seen.lock().unwrap().len(), 3, "only the new stretch is read");

    let (st, _) =
        call(&h.app, "POST", &format!("/api/books/{id}/write"), Some(json!({ "model": "fake:1b", "action": "continue", "chapterId": ch })))
            .await;
    assert_eq!(st, StatusCode::OK);
    let user = seen.lock().unwrap()[3]["messages"][1]["content"].as_str().unwrap().to_string();
    let earlier = user
        .find("# EARLIER IN THIS CHAPTER (already happened; build on it, don't tell it again)\nJo climbs to the garret.")
        .expect("the start of the chapter, told");
    assert!(earlier < user.find("# THE TEXT JUST BEFORE").unwrap());
    assert!(!user.contains("Beth plays for them."), "the prose sent covers the end");
}

/// Once every chapter in an act has a recap, the act gets one of its own,
/// written again only when a chapter's recap changes.
#[tokio::test]
async fn a_finished_act_is_recapped_once() {
    let recap = |s: &str| json!({ "summary": s });
    let (host, seen) = fake_ollama(vec![
        recap("Jo writes a play for Christmas night and rehearses it in the garret with Meg, Beth and Amy, who agree to spend their dollars on Marmee instead of on themselves."),
        recap("On Christmas morning Marmee asks the girls to give their breakfast to the Hummels, and they carry it through the snow; that night old Mr. Laurence sends over ice cream."),
        recap("The March girls make do, and give their Christmas breakfast to the Hummels."),
    ])
    .await;
    let h = harness(Some(host));
    let meta = json_call(&h.app, "POST", "/api/books", Some(json!({ "title": "Little Women" }))).await;
    let id = meta["id"].as_str().unwrap().to_string();
    let outline = json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/outline"),
        Some(json!({
            "acts": [{ "id": "act-1", "title": "Act 1", "subtitle": "Christmas" }, { "id": "act-2", "title": "Act 2" }],
            "chapters": [
                { "title": "Playing Pilgrims", "actId": "act-1" },
                { "title": "A Merry Christmas", "actId": "act-1" },
                { "title": "The Laurence Boy", "actId": "act-2" },
            ],
        })),
    )
    .await;
    let ids: Vec<String> = (0..3).map(|i| outline["chapters"][i]["id"].as_str().unwrap().to_string()).collect();
    for (ch, text) in ids.iter().zip(["Jo wrote a play in the garret.", "They carried breakfast to the Hummels.", "Jo met Laurie."]) {
        json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": text }))).await;
    }
    let fold_path = format!("/api/books/{id}/summary");
    let fold = |ch: &str| json_call(&h.app, "POST", &fold_path, Some(json!({ "model": "fake:1b", "chapterId": ch })));

    let out = fold(&ids[0]).await;
    assert_eq!(out["acts"][0].get("recap"), Some(&json!("")), "one chapter of two has a recap");
    assert!(out["recapParts"][0]["recap"].as_str().unwrap().starts_with("Jo writes a play"), "the stretch recaps go back to the editor");

    let out = fold(&ids[1]).await;
    assert_eq!(seen.lock().unwrap().len(), 3, "the chapter, then its act");
    assert!(seen.lock().unwrap()[2]["messages"][1]["content"].as_str().unwrap().contains("ACT 1, CHRISTMAS"));
    assert_eq!(out["acts"][0]["recap"], "The March girls make do, and give their Christmas breakfast to the Hummels.");
    let stored = json_call(&h.app, "GET", &format!("/api/books/{id}/outline"), None).await;
    assert_eq!(stored["acts"][0]["recap"], out["acts"][0]["recap"]);
    assert_eq!(stored["acts"][0]["recapPrint"], out["acts"][0]["recapPrint"]);

    // Folded again unchanged: the stretch and the act are both kept.
    fold(&ids[1]).await;
    assert_eq!(seen.lock().unwrap().len(), 3);
}

/// Writing a scene that calls back to an earlier chapter is sent the
/// passage it calls back to.
#[tokio::test]
async fn a_scene_is_sent_the_earlier_passage_it_calls_back_to() {
    let (host, seen) = fake_ollama(vec![]).await;
    let h = harness(Some(host));
    let meta = json_call(&h.app, "POST", "/api/books", Some(json!({ "title": "Little Women", "premise": "p" }))).await;
    let id = meta["id"].as_str().unwrap();
    let outline = json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/outline"),
        Some(json!({ "chapters": [{ "title": "The Garret" }, { "title": "Burdens" }, { "title": "Later" }] })),
    )
    .await;
    let ids: Vec<String> = outline["chapters"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).collect();
    let filler = (0..30).map(|i| format!("Meg walked to the shop on day {i}.")).collect::<Vec<_>>().join(" ");
    let texts = [
        format!("{filler} Jo hid the manuscript under the loose floorboard by the chimney."),
        "Jo knelt by the chimney and pried at the floorboard.".to_string(),
        "Laurie hid the manuscript under the loose floorboard by the chimney.".to_string(),
    ];
    for (ch, text) in ids.iter().zip(texts) {
        json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": text }))).await;
    }

    let (st, _) = call(
        &h.app,
        "POST",
        &format!("/api/books/{id}/write"),
        Some(json!({ "model": "fake:1b", "action": "continue", "chapterId": ids[1] })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let user = seen.lock().unwrap()[0]["messages"][1]["content"].as_str().unwrap().to_string();
    assert!(
        user.contains("# FROM EARLIER CHAPTERS") && user.contains("(from “The Garret”) Jo hid the manuscript under the loose floorboard"),
        "{user}"
    );
    assert!(!user.contains("Laurie hid"), "never a later chapter");
}

#[tokio::test]
async fn write_streams_with_three_layer_context() {
    let (host, seen) = fake_ollama(vec![]).await;
    let h = harness(Some(host));
    let status = json_call(&h.app, "GET", "/api/status", None).await;
    assert_eq!(status["models"][0]["name"], "fake:1b");
    assert_eq!(status["health"]["ollama"], true);

    let (id, ch) = seeded(&h).await;
    let (st, body) = call(
        &h.app,
        "POST",
        &format!("/api/books/{id}/write"),
        Some(json!({
            "model": "fake:1b", "action": "continue", "chapterId": ch,
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(String::from_utf8_lossy(&body).contains("fell."));

    // The server read the book itself: POV, summary and beats came from disk.
    let req = &seen.lock().unwrap()[0];
    assert_eq!(req["stream"], true);
    assert_eq!(req["options"]["num_predict"], 700, "generation settings reach the model");
    let sys = req["messages"][0]["content"].as_str().unwrap();
    assert!(sys.contains("Point of view: First person. Tense: Present."));
    let user = req["messages"][1]["content"].as_str().unwrap();
    assert!(user.contains("# STORY SO FAR\nJo fled the club."));
    assert!(user.contains("- the roof leaks"));
    assert!(user.contains("She waited."), "prose read from the saved chapter");
}

/// The server slices the saved chapter from the editor's UTF-16 offsets.
#[tokio::test]
async fn rewrite_slices_the_saved_chapter() {
    let (host, seen) = fake_ollama(vec![]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    // "She waited. The door 😀 creaked open." -- the emoji is two UTF-16 units.
    let start = "She waited. ".encode_utf16().count();
    let end = "She waited. The door 😀".encode_utf16().count();
    let (st, _) = call(
        &h.app,
        "POST",
        &format!("/api/books/{id}/write"),
        Some(json!({
            "model": "fake:1b", "action": "rewrite", "chapterId": ch, "start": start, "end": end, "instruction": "colder",
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let req = &seen.lock().unwrap()[0];
    let user = req["messages"][1]["content"].as_str().unwrap();
    assert!(user.contains("# THE PASSAGE\nThe door 😀\n"));
    assert!(user.contains("# THE TEXT JUST BEFORE (don't repeat it)\nShe waited."));
    assert!(user.contains("# THE TEXT JUST AFTER (don't repeat it)\ncreaked open."));
}

/// Building the structure happens on the server in one transaction: outline,
/// merged bible and meta, keeping written chapters.
#[tokio::test]
async fn build_refine_apply_and_fold() {
    let outline = json!({
        "synopsis": "S", "acts": [{ "title": "Cover" }, { "title": "Turn" }],
        "chapters": [{ "title": "1. Fresh Start", "act": 1 }, { "title": "Storm", "summary": "kept", "act": 2 }],
    });
    let bible = json!({ "characters": [{ "name": "Beth" }], "themes": ["family"], "styleGuide": "spare" });
    let refined = json!({ "acts": [{ "title": "Only" }], "chapters": [{ "title": "Storm", "act": 1 }, { "title": "Coda", "act": 1 }] });
    let (host, _) = fake_ollama(vec![outline, bible, refined, json!({ "summary": "It stormed." })]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/plan"),
        Some(json!({ "messages": [
        { "role": "assistant", "content": "Who?", "probing": "character" }, { "role": "user", "content": "Jo" },
    ] })),
    )
    .await;

    let (stages, built) = job(&h.app, &format!("/api/books/{id}/plan/build"), json!({ "model": "fake:1b" })).await;
    assert_eq!(stages, ["structure", "bible", "saving"]);
    let built = built.unwrap();
    let book = &built["book"];
    assert_eq!(built["kept"], 1);
    assert_eq!(book["meta"]["synopsis"], "S");
    assert_eq!(book["meta"]["outlineBuiltAnswers"], 1);
    let chapters = book["outline"]["chapters"].as_array().unwrap();
    assert_eq!(chapters[0]["title"], "Fresh Start");
    assert_eq!(chapters[1]["id"], ch.as_str(), "the written chapter keeps its id");
    assert!(chapters[1]["content"].as_str().unwrap().starts_with("She waited."));
    assert_eq!(book["outline"]["acts"][1]["color"], "teal", "colours assigned by the server");
    assert_eq!(book["bible"]["characters"][0]["name"], "Beth");
    assert_eq!(book["bible"]["runningSummary"], "Jo fled the club.", "existing fields survive the merge");

    let proposal =
        job(&h.app, &format!("/api/books/{id}/plan/refine-outline"), json!({ "model": "fake:1b", "notes": "shorter" })).await.1.unwrap();
    assert_eq!(proposal["chapters"].as_array().unwrap().len(), 2);
    let applied = json_call(&h.app, "POST", &format!("/api/books/{id}/plan/apply"), Some(proposal)).await;
    let chapters = applied["book"]["outline"]["chapters"].as_array().unwrap();
    assert_eq!(chapters.len(), 2);
    assert_eq!(chapters[0]["id"], ch.as_str());

    let folded = json_call(&h.app, "POST", &format!("/api/books/{id}/summary"), Some(json!({ "model": "fake:1b", "chapterId": ch }))).await;
    assert_eq!(folded["recap"], "It stormed.");
    assert!(folded["runningSummary"].as_str().unwrap().ends_with(": It stormed."), "{folded}");
    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    assert_eq!(book["bible"]["runningSummary"], folded["runningSummary"]);
    assert_eq!(book["outline"]["chapters"][0]["recap"], "It stormed.", "the recap is the chapter's own");
    assert_eq!(book["bible"]["characters"][0]["name"], "Beth", "a fold only touches the summary");
    assert_eq!(book["outline"]["chapters"][0]["summarizedWords"], folded["summarizedWords"]);
    // The fold hands back the new versions of what it wrote, so the author's
    // next save of the bible or outline isn't mistaken for a stale one.
    for key in ["bible", "outline"] {
        assert_eq!(folded["versions"][key], book["versions"][key], "{key}");
    }
}

#[tokio::test]
async fn missing_model_is_a_typed_error() {
    let h = harness(Some("127.0.0.1:1".into()));
    let (id, ch) = seeded(&h).await;
    let (st, body) =
        call(&h.app, "POST", &format!("/api/books/{id}/write"), Some(json!({ "model": "x", "action": "continue", "chapterId": ch }))).await;
    assert_eq!(st, StatusCode::BAD_GATEWAY);
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["code"], "unreachable");
}

#[tokio::test]
async fn interview_gets_one_repair_turn() {
    let (host, seen) = fake_ollama(vec![
        json!({ "noted": [], "readBack": "", "question": "And her sister?", "area": "hero", "options": [] }),
        json!({
            "noted": [{ "area": "obstacle", "fact": "Aunt March holds the purse." }],
            "readBack": "So Aunt March holds the purse.",
            "question": "What does Concord smell like in winter?",
            "area": "place",
            "options": ["Woodsmoke", "Ink and snow"],
        }),
    ])
    .await;
    let h = harness(Some(host));
    let (id, _) = seeded(&h).await;
    json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/plan"),
        Some(json!({ "messages": [
        { "role": "assistant", "content": "Who is she?", "probing": "character" }, { "role": "user", "content": "Jo" },
        { "role": "assistant", "content": "Who stands in her way?", "probing": "obstacle" }, { "role": "user", "content": "Aunt March" },
    ] })),
    )
    .await;
    let out = json_call(&h.app, "POST", &format!("/api/books/{id}/plan/next-question"), Some(json!({ "model": "fake:1b" }))).await;
    assert_eq!(out["probing"], "place");
    assert_eq!(out["noted"], json!([{ "area": "obstacle", "fact": "Aunt March holds the purse." }]));
    assert_eq!(out["readBack"], "So Aunt March holds the purse.");
    assert_eq!(out["options"], json!(["Woodsmoke", "Ink and snow"]));
    let calls = seen.lock().unwrap();
    assert_eq!(calls.len(), 2);
    // The answer is constrained to the interview schema: the question to open
    // areas only, which still include the one the answer being read was asked about.
    assert_eq!(calls[0]["format"]["type"], "object");
    let open = calls[0]["format"]["properties"]["area"]["enum"].as_array().unwrap();
    assert_eq!(open.len(), 6);
    assert!(!open.contains(&json!("hero")) && open.contains(&json!("obstacle")));
    // The window fits the request (and the answer's room), and only grows.
    let need =
        providers::prompt_tokens(&sagaloom_core::model::message::Message::list(calls[0]["messages"].as_array().unwrap()), None) + 4096;
    let window = calls[0]["options"]["num_ctx"].as_u64().unwrap();
    assert!(window >= need && window.is_power_of_two(), "{window} for {need}");
    assert!(calls[1]["options"]["num_ctx"].as_u64().unwrap() >= window);
    assert!(
        calls[0]["messages"][1]["content"].as_str().unwrap().contains("AUTHOR (latest answer): Aunt March"),
        "transcript read from disk"
    );
    let repair = calls[1]["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap();
    assert!(repair.contains("That turn doesn't fit"));
}

/// A first reader's notes point at real sentences, in the chapter's order;
/// notes on sentences that don't exist, or of no known kind, are dropped.
#[tokio::test]
async fn the_beta_reader_points_at_its_sentences() {
    let (host, seen) = fake_ollama(vec![json!({
        "notes": [
            { "kind": "works", "sentence": 2, "note": "The creak lands." },
            { "kind": "pacing", "sentence": 1, "note": "A slow start." },
            { "kind": "pacing", "sentence": 9, "note": "Not a sentence." },
            { "kind": "grammar", "sentence": 1, "note": "Not a kind." },
        ],
        "ending": { "pull": "some", "why": "The door is open." },
    })])
    .await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let (_, out) = job(&h.app, &format!("/api/books/{id}/chapters/{ch}/critique"), json!({ "model": "fake:1b" })).await;
    let out = out.unwrap();
    let notes = out["notes"].as_array().unwrap();
    assert_eq!(notes.iter().map(|n| n["kind"].as_str().unwrap()).collect::<Vec<_>>(), ["pacing", "works"]);
    assert_eq!(notes[1]["quote"], "The door 😀 creaked open.");
    // UTF-16 offsets: "She waited. " is 12 units.
    assert_eq!((notes[1]["start"].as_u64(), notes[1]["end"].as_u64()), (Some(12), Some(37)));
    assert_eq!(out["ending"]["pull"], "some");
    let prompt = seen.lock().unwrap()[0]["messages"][1]["content"].as_str().unwrap().to_string();
    assert!(prompt.contains("[2] The door 😀 creaked open.") && prompt.contains("Jo fled the club."), "{prompt}");
}

/// The voice is read once there's enough text; an example the text doesn't
/// contain is dropped from its rule.
#[tokio::test]
async fn the_voice_is_read_from_the_chapters() {
    let (host, seen) = fake_ollama(vec![json!({
        "rules": [
            { "rule": "Short, flat sentences.", "example": "Jo waited." },
            { "rule": "Weather as mood.", "example": "A storm no one saw coming." },
            { "rule": "", "example": "" },
        ],
    })])
    .await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let (status, _) = call(&h.app, "POST", &format!("/api/books/{id}/voice"), Some(json!({ "model": "fake:1b" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "seven words is too few");
    let text = (0..80).map(|i| format!("Jo waited. The tide turned {i} times.")).collect::<Vec<_>>().join("\n\n");
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": text }))).await;
    let (_, out) = job(&h.app, &format!("/api/books/{id}/voice"), json!({ "model": "fake:1b" })).await;
    let out = out.unwrap();
    assert_eq!(out["guide"], "- Short, flat sentences. (“Jo waited.”)\n- Weather as mood.");
    assert!(out["measures"][0].as_str().unwrap().starts_with("Sentences average 3.5 words"), "{}", out["measures"]);
    let prompt = seen.lock().unwrap()[0]["messages"][1]["content"].as_str().unwrap().to_string();
    assert!(
        prompt.contains("PASSAGE 1:\nJo waited.") && prompt.contains("Words the author returns to: tide, times, turned, waited."),
        "{prompt}"
    );
}

/// A model's report card: checking, reading and writing, graded and kept.
#[tokio::test]
async fn a_model_gets_a_report_card() {
    let prose = "The wick took at last. She watched the flame climb and steady, and she turned to the window. ".repeat(5);
    let (host, seen) = fake_ollama(vec![
        json!({ "contradiction": true }),
        json!({ "contradiction": true }),
        json!({ "people": [{ "name": "Laurie", "fact": "her friend" }], "places": [{ "name": "Plumfield", "fact": "where he walked" }] }),
        json!({ "ollama": { "message": { "role": "assistant", "content": prose }, "done": true } }),
    ])
    .await;
    let h = harness(Some(host));
    let (_, out) = job(&h.app, "/api/models/report", json!({ "model": "fake:1b" })).await;
    let card = &out.unwrap()["report"];
    assert_eq!(card["checking"]["note"], "Flagged a sentence that contradicts nothing.");
    assert_eq!(card["reading"]["ok"], true);
    assert_eq!(card["writing"]["ok"], true, "{}", card["writing"]);
    // The writing test asks for prose, not JSON.
    assert!(seen.lock().unwrap()[3].get("format").is_none());
    let kept = json_call(&h.app, "GET", "/api/models/reports", None).await;
    assert_eq!(kept["reports"]["fake:1b"]["reading"]["ok"], true);
}

/// Arcs are read for the characters a chapter names, from where each stood
/// before; writing a chapter tells the model where they stand by its end.
#[tokio::test]
async fn character_arcs_are_read_and_written_to() {
    let (host, seen) = fake_ollama(vec![json!({
        "characters": [
            { "name": "Jo", "stands": "She knows the club lied.", "sentence": 2 },
            { "name": "Jo", "stands": "A second answer for her.", "sentence": 1 },
            { "name": "Jo", "stands": "", "sentence": 1 },
        ],
    })])
    .await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let outline = json_call(&h.app, "GET", &format!("/api/books/{id}/outline"), None).await;
    let mut chapters = outline["chapters"].as_array().unwrap().clone();
    chapters.insert(0, json!({ "title": "Before" }));
    let outline = json_call(&h.app, "PUT", &format!("/api/books/{id}/outline"), Some(json!({ "chapters": chapters }))).await;
    let first = outline["chapters"][0]["id"].as_str().unwrap().to_string();
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": "Jo waited. The door creaked open." })))
        .await;
    let bible = json!({ "characters": [
        { "name": "Jo", "arc": "From loyal to free.", "arcSteps": { first.clone(): "She trusts the club.", ch.clone(): "She doubts." } },
        { "name": "Beth", "description": "Not in this chapter." },
    ] });
    json_call(&h.app, "PATCH", &format!("/api/books/{id}/bible"), Some(bible)).await;

    let (_, out) = job(&h.app, &format!("/api/books/{id}/chapters/{ch}/arcs"), json!({ "model": "fake:1b" })).await;
    let steps = out.unwrap()["steps"].clone();
    assert_eq!(steps, json!([{ "name": "Jo", "stands": "She knows the club lied.", "quote": "The door creaked open." }]));
    {
        let calls = seen.lock().unwrap();
        let prompt = calls[0]["messages"][1]["content"].as_str().unwrap();
        assert!(prompt.contains("- Jo. Their arc: From loyal to free. Before this chapter: She trusts the club.\n"), "{prompt}");
        assert!(!prompt.contains("Beth"), "only who the chapter names");
        assert_eq!(calls[0]["format"]["properties"]["characters"]["items"]["properties"]["name"]["enum"], json!(["Jo"]));
    }
    let (status, _) =
        call(&h.app, "POST", &format!("/api/books/{id}/write"), Some(json!({ "model": "fake:1b", "chapterId": ch, "action": "continue" })))
            .await;
    assert_eq!(status, StatusCode::OK);
    let prompt = seen.lock().unwrap().last().unwrap()["messages"][1]["content"].as_str().unwrap().to_string();
    assert!(prompt.contains("Where characters stand by the end of it:\n- Jo: She doubts."), "{prompt}");
}

/// A tidy that drops too many names gets one more turn, told which.
#[tokio::test]
async fn tidy_puts_back_what_it_dropped() {
    let before =
        "Keeper of the Low Light. Born: 1901 in Vell, Boston. Sister of Beth and Laurie. Rows to Plumfield at dawn. Afraid of deep water.";
    let (host, seen) = fake_ollama(vec![
        json!({ "description": "Keeper of the light, afraid of deep water." }),
        json!({ "description": "Keeper of the Low Light, born 1901 in Vell, Boston. Sister of Beth and Laurie; rows to Plumfield." }),
        json!({ "description": "A keeper." }),
        json!({ "description": "A keeper." }),
    ])
    .await;
    let h = harness(Some(host));
    let (id, _) = seeded(&h).await;
    json_call(&h.app, "PATCH", &format!("/api/books/{id}/bible"), Some(json!({ "characters": [{ "name": "Jo", "description": before }] })))
        .await;
    let body = json!({ "kind": "character", "name": "Jo", "model": "fake:1b" });
    let (_, out) = job(&h.app, &format!("/api/books/{id}/bible/tidy"), body.clone()).await;
    let out = out.unwrap();
    assert!(out["after"].as_str().unwrap().contains("Plumfield"));
    {
        let calls = seen.lock().unwrap();
        assert_eq!(calls.len(), 2);
        let repair = calls[1]["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap();
        assert!(repair.contains("1901") && repair.contains("Plumfield"), "{repair}");
    }
    // Still short after the second turn: refused, saying what went missing.
    let (_, out) = job(&h.app, &format!("/api/books/{id}/bible/tidy"), body).await;
    let err = out.unwrap_err();
    assert!(err["error"].as_str().unwrap().contains("left out too much (Low"), "{err}");
}

/// A picture book keeps its single act through a refine, and a chapter
/// target is enforced by the schema.
#[tokio::test]
async fn picture_book_refine_keeps_its_act() {
    let spread = |t: &str, act: u8| json!({ "title": t, "summary": "s", "beats": [], "act": act });
    let refined =
        json!({ "acts": [{ "n": 1, "title": "Dusk" }, { "n": 2, "title": "Night" }], "chapters": [spread("Dusk", 1), spread("Night", 2)] });
    let (host, seen) = fake_ollama(vec![refined]).await;
    let h = harness(Some(host));
    let meta = json_call(&h.app, "POST", "/api/books", Some(json!({ "title": "Peter", "kind": "picture", "premise": "p" }))).await;
    let id = meta["id"].as_str().unwrap();
    let one = json!([{ "id": "act-1", "title": "The book", "subtitle": "2 spreads" }]);
    json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/outline"),
        Some(json!({ "acts": one, "chapters": [{ "title": "A" }, { "title": "B" }] })),
    )
    .await;
    let body = json!({ "model": "fake:1b", "notes": "n", "targetChapters": 2 });
    let out = job(&h.app, &format!("/api/books/{id}/plan/refine-outline"), body).await.1.unwrap();
    assert_eq!(out["acts"].as_array().unwrap().len(), 1);
    assert_eq!(out["acts"][0]["title"], "The book");
    let chapters = &seen.lock().unwrap()[0]["format"]["properties"]["chapters"];
    assert_eq!((chapters["minItems"].as_u64(), chapters["maxItems"].as_u64()), (Some(2), Some(2)));
}

/// The model designs the pages; its answer is clamped, stored and versioned.
#[tokio::test]
async fn the_model_designs_the_pages() {
    let answer = json!({
        "closestPreset": "modern", "trim": "5x8", "font": "baskerville", "size": 40, "leading": 1.5, "align": "left",
        "indent": 1, "spacing": 0, "firstLine": "smallcaps", "openerStyle": "rule", "numbering": "words", "ornament": "✦",
        "sceneBreak": "⁂", "runningHead": "chapter", "folio": "bottom-outer",
        "margins": { "top": 0.7, "bottom": 0.8, "inner": 0.9, "outer": 0.6 },
        "tint": "#fffaf0", "ink": "#111111", "accent": "#aa3300", "texture": "linen", "rationale": "Tight and tense."
    });
    let (host, seen) = fake_ollama(vec![answer]).await;
    let h = harness(Some(host));
    let (id, _) = seeded(&h).await;
    let out =
        json_call(&h.app, "POST", &format!("/api/books/{id}/design/suggest"), Some(json!({ "model": "fake:1b", "brief": "noir" }))).await;
    assert_eq!(out["rationale"], "Tight and tense.");
    assert_eq!(out["design"]["trim"]["id"], "5x8");
    assert_eq!(out["design"]["type"]["fontId"], "baskerville");
    assert_eq!(out["design"]["type"]["size"], 24.0, "clamped");
    assert_eq!(out["design"]["preset"], "custom");
    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    assert_eq!(book["design"], out["design"]);
    assert_eq!(book["versions"]["design"], out["versions"]["design"]);
    let calls = seen.lock().unwrap();
    assert_eq!(calls[0]["format"]["properties"]["font"]["enum"][0], "garamond");
    assert!(calls[0]["messages"][1]["content"].as_str().unwrap().contains("# WHAT THE AUTHOR WANTS\nnoir\n"));
}

/// A font picked in the desktop app arrives as plain bytes; its name says what it is.
#[tokio::test]
async fn uploads_without_a_type_go_by_their_name() {
    let h = harness(None);
    let (id, _) = seeded(&h).await;
    let req = Request::builder()
        .method("POST")
        .uri(format!("/api/books/{id}/assets?name=Quill.WOFF2&kind=font"))
        .header("content-type", "application/octet-stream")
        .body(Body::from(vec![1u8, 2, 3]))
        .unwrap();
    let res = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let item: Value = serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(item["mime"], "font/woff2");
}

/// A stored file is served from the app's own origin, so only the types the
/// app shows are taken, and none of them can run as a page.
#[tokio::test]
async fn assets_only_take_and_serve_known_types() {
    let h = harness(None);
    let (id, _) = seeded(&h).await;
    let upload = |name: &str, kind: &str, mime: &str| {
        Request::builder()
            .method("POST")
            .uri(format!("/api/books/{id}/assets?name={name}&kind={kind}"))
            .header("content-type", mime)
            .body(Body::from(b"<script>alert(1)</script>".to_vec()))
            .unwrap()
    };
    for (name, kind, mime) in [("x.html", "font", "text/html"), ("x.html", "image", "text/html"), ("x.png", "font", "image/png")] {
        let res = h.app.clone().oneshot(upload(name, kind, mime)).await.unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST, "{kind} as {mime}");
    }
    let res = h.app.clone().oneshot(upload("garret.svg", "image", "image/svg+xml")).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let item: Value = serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let asset = item["id"].as_str().unwrap();

    // An index brought in by an import may say anything about a file.
    let index = h.books.join(&id).join("assets/index.json");
    let text = std::fs::read_to_string(&index).unwrap().replace("image/svg+xml", "text/html");
    std::fs::write(&index, text).unwrap();
    let req = Request::builder().uri(format!("/api/books/{id}/assets/{asset}/raw")).body(Body::empty()).unwrap();
    let res = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "application/octet-stream");
    assert_eq!(res.headers()["x-content-type-options"], "nosniff");
    assert!(res.headers()["content-security-policy"].to_str().unwrap().starts_with("sandbox"));
}

/// An answer cut off at the output limit is reported as such, not as an
/// empty structure.
#[tokio::test]
async fn truncated_answers_are_reported() {
    let cut = json!({ "message": { "role": "assistant", "content": "{\"acts\":[{\"n\":1,\"title\":\"The Sto" }, "done_reason": "length" });
    let (host, _) = fake_ollama(vec![json!({ "ollama": cut })]).await;
    let h = harness(Some(host));
    let (id, _) = seeded(&h).await;
    let err =
        job(&h.app, &format!("/api/books/{id}/plan/refine-outline"), json!({ "model": "fake:1b", "notes": "n" })).await.1.unwrap_err();
    assert_eq!(err["code"], "upstream");
    assert!(err["error"].as_str().unwrap().contains("ran out of room"));
}

/// A small model that closes a string with `”` believes it has finished:
/// its answer is cut there and finished as meant, and a chance abort on a
/// repeated token is asked once more.
#[tokio::test]
async fn spilled_and_aborted_answers_still_come_back() {
    let aborted = json!({ "error": "prediction aborted, token repeat limit reached" });
    let run_on = "{\"names\":[\"Ysolde\",\"Hannah Mullet\u{201d} \u{a0}] 12 names. 12 names. 12 names.";
    let spilled = json!({ "message": { "role": "assistant", "content": run_on }, "done_reason": "length" });
    let (host, seen) = fake_ollama(vec![json!({ "ollama": aborted }), json!({ "ollama": spilled })]).await;
    let h = harness(Some(host));
    let (id, _) = seeded(&h).await;
    let out = json_call(&h.app, "POST", &format!("/api/books/{id}/names"), Some(json!({ "model": "fake:1b", "for": "a cook" }))).await;
    assert_eq!(out["names"], json!(["Ysolde", "Hannah Mullet"]));
    let calls = seen.lock().unwrap();
    assert_eq!(calls.len(), 2, "asked again once");
    assert_eq!(calls[1]["stream"], true);
}

/// A cloud stream that fails midway must surface the provider's error, not
/// end as an empty success.
#[tokio::test]
async fn cloud_stream_errors_are_reported() {
    use axum::routing::post;
    let app = Router::new().route(
        "/chat/completions",
        post(|| async {
            "data: {\"choices\":[{\"delta\":{\"content\":\"Rain \"}}]}\n\ndata: {\"error\":{\"message\":\"overloaded\"}}\n\n"
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let h = harness(None);
    json_call(
        &h.app,
        "PUT",
        "/api/settings",
        Some(json!({ "cloud": { "enabled": true, "service": "openai", "baseUrl": base, "apiKey": "k" } })),
    )
    .await;
    let (id, ch) = seeded(&h).await;
    let (st, body) = call(
        &h.app,
        "POST",
        &format!("/api/books/{id}/write"),
        Some(json!({ "model": "cloud:gpt", "action": "continue", "chapterId": ch })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let lines: Vec<Value> = String::from_utf8_lossy(&body).lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert!(lines[0]["context"]["bible"].is_array(), "the stream opens with what went with the request");
    assert_eq!(lines[1]["message"]["content"], "Rain ");
    assert_eq!(lines.last().unwrap()["error"], "overloaded");
    assert_eq!(lines.last().unwrap()["code"], "upstream");
}

/// A fake cloud provider: records request bodies and answers from a closure.
async fn fake_cloud(answer: fn(&Value) -> (StatusCode, Value)) -> (String, Arc<Mutex<Vec<Value>>>) {
    use axum::routing::post;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen2 = seen.clone();
    let handler = move |axum::Json(body): axum::Json<Value>| {
        let seen = seen2.clone();
        async move {
            seen.lock().unwrap().push(body.clone());
            let (status, reply) = answer(&body);
            (status, axum::Json(reply))
        }
    };
    let app = Router::new().route("/chat/completions", post(handler.clone())).route("/messages", post(handler));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, seen)
}

async fn with_cloud(h: &Harness, service: &str, base: &str) {
    json_call(
        &h.app,
        "PUT",
        "/api/settings",
        Some(json!({ "cloud": { "enabled": true, "service": service, "baseUrl": base, "apiKey": "k" } })),
    )
    .await;
}

/// An OpenAI-compatible server that only knows plain JSON mode still works:
/// the strict schema request is rejected, and the call is retried.
#[tokio::test]
async fn openai_compatible_falls_back_to_json_mode() {
    let (base, seen) = fake_cloud(|body| {
        if body["response_format"]["type"] == "json_schema" {
            (StatusCode::BAD_REQUEST, json!({ "error": { "message": "response_format json_schema is not supported" } }))
        } else {
            let content = json!({ "question": "Where?", "area": "place" }).to_string();
            (StatusCode::OK, json!({ "choices": [{ "message": { "content": content } }] }))
        }
    })
    .await;
    let h = harness(None);
    with_cloud(&h, "openai", &base).await;
    let (id, _) = seeded(&h).await;
    let out = json_call(&h.app, "POST", &format!("/api/books/{id}/plan/next-question"), Some(json!({ "model": "cloud:gpt" }))).await;
    assert_eq!(out["probing"], "place");
    let calls = seen.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0]["response_format"]["json_schema"]["name"], "interview_turn");
    assert_eq!(calls[0]["response_format"]["json_schema"]["strict"], true);
    assert_eq!(calls[1]["response_format"]["type"], "json_object");
}

/// Anthropic has no JSON mode: the schema becomes a forced tool call, and the
/// tool's input is the answer.
#[tokio::test]
async fn anthropic_answers_through_a_forced_tool() {
    let (base, seen) = fake_cloud(|_| {
        (StatusCode::OK, json!({ "content": [{ "type": "tool_use", "name": "answer", "input": { "summary": "It stormed." } }] }))
    })
    .await;
    let h = harness(None);
    with_cloud(&h, "anthropic", &base).await;
    let (id, ch) = seeded(&h).await;
    let folded =
        json_call(&h.app, "POST", &format!("/api/books/{id}/summary"), Some(json!({ "model": "cloud:claude", "chapterId": ch }))).await;
    assert_eq!(folded["recap"], "It stormed.");
    let calls = seen.lock().unwrap();
    assert_eq!(calls[0]["tool_choice"], json!({ "type": "tool", "name": "answer" }));
    assert_eq!(calls[0]["tools"][0]["input_schema"]["required"], json!(["summary"]));
}

/// A chapter read before is not read again until something it was read
/// with changes; asking for a fresh reading reads it anyway.
#[tokio::test]
async fn unchanged_chapters_are_not_read_twice() {
    let note = |n: &str| json!({ "notes": [{ "kind": "works", "sentence": 1, "note": n }], "ending": { "pull": "some", "why": "." } });
    let (host, seen) = fake_ollama(vec![note("First."), note("Fresh."), note("Changed.")]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let path = format!("/api/books/{id}/chapters/{ch}/critique");
    let (_, first) = job(&h.app, &path, json!({ "model": "fake:1b" })).await;
    assert_eq!(first.unwrap()["notes"][0]["note"], "First.");
    let (stages, again) = job(&h.app, &path, json!({ "model": "fake:1b" })).await;
    let again = again.unwrap();
    assert_eq!((again["notes"][0]["note"].as_str(), again["cached"].as_bool()), (Some("First."), Some(true)));
    assert!(stages.is_empty(), "nothing to read: {stages:?}");
    assert_eq!(seen.lock().unwrap().len(), 1);
    // Kept in the book's own folder, so it goes where the book goes, but left out of an export.
    assert_eq!(std::fs::read_dir(h.books.join(&id).join("results")).unwrap().count(), 1);
    let (_, zip) = call(&h.app, "GET", &format!("/api/books/{id}/export.zip"), None).await;
    let names: Vec<String> = zip::ZipArchive::new(Cursor::new(zip)).unwrap().file_names().map(|n| n.unwrap().to_string()).collect();
    assert!(names.iter().all(|n| !n.contains("/results/")), "{names:?}");

    let (_, fresh) = job(&h.app, &path, json!({ "model": "fake:1b", "fresh": true })).await;
    assert_eq!(fresh.unwrap()["notes"][0]["note"], "Fresh.");
    // Editing the book's meta (its tags here) changes nothing the reading used.
    json_call(&h.app, "PATCH", &format!("/api/books/{id}/meta"), Some(json!({ "tags": ["draft"] }))).await;
    let (_, tagged) = job(&h.app, &path, json!({ "model": "fake:1b" })).await;
    assert_eq!(tagged.unwrap()["notes"][0]["note"], "Fresh.", "the fresh reading is the one kept");
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": "She waited longer." }))).await;
    let (_, changed) = job(&h.app, &path, json!({ "model": "fake:1b" })).await;
    let changed = changed.unwrap();
    assert_eq!((changed["notes"][0]["note"].as_str(), changed.get("cached")), (Some("Changed."), None));
    assert_eq!(seen.lock().unwrap().len(), 3);
}

/// A kept continuity check is recorded again with the chapter, so the
/// stored check matches the text it was about.
#[tokio::test]
async fn a_kept_continuity_check_is_recorded_again() {
    let (host, seen) = fake_ollama(vec![json!({}), json!({})]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let path = format!("/api/books/{id}/chapters/{ch}/continuity");
    let original = "She waited. The door 😀 creaked open.";
    job(&h.app, &path, json!({ "model": "fake:1b" })).await.1.unwrap();
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": "Another text." }))).await;
    let other = job(&h.app, &path, json!({ "model": "fake:1b" })).await.1.unwrap();
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": original }))).await;
    let back = job(&h.app, &path, json!({ "model": "fake:1b" })).await.1.unwrap();
    assert_eq!(back["cached"], true);
    assert_ne!(back["version"], other["version"]);
    let book = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await;
    assert_eq!(book["continuity"][&ch]["version"], back["version"], "the record is about the text as it is");
    assert_eq!(seen.lock().unwrap().len(), 2);
}

/// Dialogue that doesn't sound like its speaker: who speaks is read first,
/// then each line long enough to tell is asked about on its own, and a
/// "doesn't sound like them" must hold two times of three.
#[tokio::test]
async fn lines_that_do_not_sound_like_their_speaker_are_found() {
    let (host, seen) = fake_ollama(vec![
        json!({ "lines": [
            { "line": 1, "speaker": "Jo" },
            { "line": 2, "speaker": "Laurie" },
            { "line": 3, "speaker": "Laurie" },
            { "line": 9, "speaker": "Jo" },
        ] }),
        // Jo's line, the only one long enough to ask about: twice not her.
        json!({ "heard": "ornate and formal", "soundsLikeThem": false }),
        json!({ "heard": "ornate", "soundsLikeThem": false }),
    ])
    .await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let text = "Jo turned. “The evening light is a benediction upon the waters,” she said.\nLaurie shrugged. “Tide’s turning.”\n“Damn the tide,” Laurie said.\nThe boat rocked.";
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": text }))).await;
    let path = format!("/api/books/{id}/chapters/{ch}/voices");
    let (status, _) = call(&h.app, "POST", &path, Some(json!({ "model": "fake:1b" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "no voices in the bible yet");
    let bible = json!({ "characters": [
        { "name": "Jo", "voice": "Clipped and plain.", "lines": ["Get in.", "No."] },
        { "name": "Laurie", "voice": "Gentle; never swears." },
        { "name": "Beth", "voice": "Not in this chapter." },
    ] });
    json_call(&h.app, "PATCH", &format!("/api/books/{id}/bible"), Some(bible)).await;
    let (stages, out) = job(&h.app, &path, json!({ "model": "fake:1b" })).await;
    let out = out.unwrap();
    assert_eq!(stages, ["reading", "listening"]);
    assert_eq!(out["lines"], 3);
    assert_eq!(
        out["slips"],
        json!([{
            "speaker": "Jo", "why": "Ornate and formal.",
            "quote": "The evening light is a benediction upon the waters,", "start": 12, "end": 63,
        }])
    );
    let calls = seen.lock().unwrap();
    assert_eq!(calls.len(), 3, "short lines fit anyone: not asked about");
    let prompt = calls[0]["messages"][1]["content"].as_str().unwrap();
    assert!(prompt.contains("- Jo: Clipped and plain. Says things like “Get in.” “No.”"), "{prompt}");
    assert!(
        prompt.contains("[3] “Damn the tide,” Laurie said.") && !prompt.contains("The boat rocked") && !prompt.contains("Beth"),
        "{prompt}"
    );
    assert_eq!(calls[0]["format"]["properties"]["lines"]["items"]["properties"]["speaker"]["enum"], json!(["Jo", "Laurie", "other"]));
    assert!(calls[1]["messages"][1]["content"].as_str().unwrap().contains("HOW Jo TALKS: Clipped and plain."));
}

/// The directions are asked for with what a continuation is sent, so the
/// model has read all but the task.
#[tokio::test]
async fn what_if_offers_directions_from_where_the_text_ends() {
    let (host, seen) = fake_ollama(vec![json!({ "directions": [
        { "title": "The door was never locked.", "what": "Someone has been coming and going." },
        { "title": "the door was never locked", "what": "The same idea again." },
        { "title": "", "what": "No title." },
        { "title": "Laurie comes home", "what": "He isn't alone." },
    ] })])
    .await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let out = json_call(&h.app, "POST", &format!("/api/books/{id}/what-if"), Some(json!({ "model": "fake:1b", "chapterId": ch }))).await;
    assert_eq!(
        out["directions"],
        json!([
            { "title": "The door was never locked", "what": "Someone has been coming and going." },
            { "title": "Laurie comes home", "what": "He isn't alone." },
        ])
    );
    call(&h.app, "POST", &format!("/api/books/{id}/write"), Some(json!({ "model": "fake:1b", "chapterId": ch, "action": "continue" })))
        .await;
    let calls = seen.lock().unwrap();
    let (asked, wrote) = (calls[0]["messages"][1]["content"].as_str().unwrap(), calls[1]["messages"][1]["content"].as_str().unwrap());
    let shared = asked.find("# TASK").unwrap();
    assert_eq!(asked[..shared], wrote[..shared], "the same prompt up to the task");
    assert!(asked[shared..].contains("three different directions"));
    assert_eq!(calls[0]["options"]["temperature"], calls[1]["options"]["temperature"], "the writer's options");
}

/// The kit is written from the outline and checked: a name the book never
/// uses is pointed out, and opening it again costs nothing.
#[tokio::test]
async fn a_submission_kit_is_written_from_the_outline() {
    let long = |s: &str| json!({ "text": format!("{s} {}", "The tide turns. ".repeat(80)) });
    let (host, seen) = fake_ollama(vec![
        // Too short: asked again, and the longer one is kept.
        json!({ "text": "Jo flees." }),
        json!({ "text": format!("{} Her friend Bartholomew helps her reach Plumfield.", "Jo flees the club. ".repeat(80)) }),
        long("One storm. One door. Will Jo open it?"),
        long("Jo has one night to choose. [comparable titles]"),
        json!({}),
    ])
    .await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let path = format!("/api/books/{id}/kit");
    let (status, _) = call(&h.app, "POST", &path, Some(json!({ "model": "fake:1b" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "no summaries yet");
    let outline = json!({ "chapters": [
        { "id": ch, "title": "Storm", "summary": "Jo waits out the storm at Plumfield." },
        { "title": "Door", "summary": "The door opens on the club." },
    ] });
    json_call(&h.app, "PUT", &format!("/api/books/{id}/outline"), Some(outline)).await;
    json_call(
        &h.app,
        "PATCH",
        &format!("/api/books/{id}/bible"),
        Some(json!({ "characters": [{ "name": "Jo", "arc": "Loyal to free." }] })),
    )
    .await;
    let (stages, out) = job(&h.app, &path, json!({ "model": "fake:1b" })).await;
    let out = out.unwrap();
    assert_eq!(stages, ["synopsis", "synopsis", "blurb", "query", "checking"], "asking again is said");
    let pieces = out["pieces"].as_array().unwrap();
    assert_eq!(pieces.iter().map(|p| p["piece"].as_str().unwrap()).collect::<Vec<_>>(), ["synopsis", "blurb", "query"]);
    assert_eq!(pieces[0]["strangers"], json!(["Bartholomew"]), "Plumfield is in the outline");
    assert_eq!(pieces[2]["strangers"], json!([]), "placeholders are the author's");
    assert_eq!(out["words"], 7);
    {
        let calls = seen.lock().unwrap();
        let prompt = calls[0]["messages"][1]["content"].as_str().unwrap();
        assert!(prompt.contains("1. Storm: Jo waits out the storm at Plumfield.") && prompt.contains("- Jo: "), "{prompt}");
        assert!(prompt.contains("one-page synopsis") && prompt.contains("About 7 words."), "{prompt}");
        let again = calls[1]["messages"].as_array().unwrap();
        assert_eq!(again.last().unwrap()["content"].as_str().unwrap().split('.').next(), Some("That is only 2 words"));
    }
    let again = job(&h.app, &path, json!({ "model": "fake:1b" })).await.1.unwrap();
    assert_eq!(again["cached"], true);
    assert_eq!(seen.lock().unwrap().len(), 5);
}

/// Names are offered for the setting, never one the book has.
#[tokio::test]
async fn names_are_offered_unlike_the_cast() {
    let (host, seen) = fake_ollama(vec![json!({ "names": ["John Brooke.", "Jo", "john brooke", "Bob!", "Ysolde", ""] })]).await;
    let h = harness(Some(host));
    let (id, _) = seeded(&h).await;
    json_call(
        &h.app,
        "PATCH",
        &format!("/api/books/{id}/bible"),
        Some(json!({ "characters": [{ "name": "Jo" }], "locations": [{ "name": "Plumfield" }] })),
    )
    .await;
    let out = json_call(&h.app, "POST", &format!("/api/books/{id}/names"), Some(json!({ "model": "fake:1b", "for": "a coachman" }))).await;
    assert_eq!(out["names"], json!(["John Brooke", "Ysolde"]));
    let prompt = seen.lock().unwrap()[0]["messages"][1]["content"].as_str().unwrap().to_string();
    assert!(prompt.contains("NAMES THE BOOK ALREADY HAS: Jo, Plumfield") && prompt.contains("The new one is: a coachman"), "{prompt}");
}

/// Warming sends what Continue would, with the window Continue will get,
/// and asks for one token: the model loads and reads the prompt ahead.
#[tokio::test]
async fn the_writing_model_is_warmed_with_what_continue_sends() {
    let (host, seen) =
        fake_ollama(vec![json!({ "ollama": { "message": { "role": "assistant", "content": "R" }, "done_reason": "length" } })]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let out = json_call(&h.app, "POST", &format!("/api/books/{id}/warm"), Some(json!({ "model": "fake:1b", "chapterId": ch }))).await;
    assert_eq!(out["ok"], true);
    call(&h.app, "POST", &format!("/api/books/{id}/write"), Some(json!({ "model": "fake:1b", "chapterId": ch, "action": "continue" })))
        .await;
    let calls = seen.lock().unwrap();
    let (warmed, wrote) = (&calls[0], &calls[1]);
    assert_eq!(warmed["options"]["num_predict"], 1);
    assert_eq!(warmed["options"]["num_ctx"], wrote["options"]["num_ctx"], "the same window: no reload");
    assert_eq!(warmed["messages"], wrote["messages"], "the same prompt, read ahead");
    assert_eq!(warmed["keep_alive"], "30m");
}

/// A model is installed through Ollama, its download reported as it goes.
#[tokio::test]
async fn models_are_installed_with_their_progress() {
    let (host, _) = fake_ollama(vec![]).await;
    let h = harness(Some(host));
    let (stages, out) = job(&h.app, "/api/models/pull", json!({ "model": "hermes3:8b" })).await;
    assert_eq!(out.unwrap()["model"], "hermes3:8b");
    assert_eq!(stages.len(), 4, "{stages:?}");
    let (_, body) = call(&h.app, "POST", "/api/models/pull", Some(json!({ "model": "hermes3:8b" }))).await;
    let text = String::from_utf8(body).unwrap();
    assert!(text.contains("Downloading hermes3:8b: 25% of 4.0 GB") && text.contains("hermes3:8b: success"), "{text}");
    let (_, failed) = job(&h.app, "/api/models/pull", json!({ "model": "nope:1b" })).await;
    assert!(failed.unwrap_err()["error"].as_str().unwrap().contains("couldn't install nope:1b"));
    let (status, _) = call(&h.app, "POST", "/api/models/pull", Some(json!({ "model": "two words" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// Three versions of a passage, asked for with the rewrite's own prompt.
#[tokio::test]
async fn a_passage_comes_back_three_ways() {
    let (host, seen) =
        fake_ollama(vec![json!({ "versions": ["The door groaned open.", " ", "the door groaned open.", "It opened.", "Creak."] })]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    // "The door 😀 creaked open." starts at 12, in UTF-16.
    let out = json_call(
        &h.app,
        "POST",
        &format!("/api/books/{id}/write/versions"),
        Some(json!({ "model": "fake:1b", "chapterId": ch, "start": 12, "end": 37, "instruction": "" })),
    )
    .await;
    assert_eq!(out["versions"], json!(["The door groaned open.", "It opened.", "Creak."]));
    let calls = seen.lock().unwrap();
    let prompt = calls[0]["messages"][1]["content"].as_str().unwrap();
    assert!(prompt.contains("# THE PASSAGE\nThe door 😀 creaked open.\n") && prompt.contains("three different ways"), "{prompt}");
    assert!(prompt.contains("HOW IT FITS"));
    assert!(calls[0]["options"]["temperature"].as_f64().unwrap() >= 0.9);
}

/// The manuscript comes out in standard manuscript format, and reads back
/// in as the same book.
#[tokio::test]
async fn the_manuscript_exports_as_word_and_reads_back() {
    let h = harness(None);
    let meta = json_call(&h.app, "POST", "/api/books", Some(json!({ "title": "Little Men", "author": "Jo Bhaer" }))).await;
    let id = meta["id"].as_str().unwrap().to_string();
    let outline = json_call(
        &h.app,
        "PUT",
        &format!("/api/books/{id}/outline"),
        Some(json!({ "chapters": [{ "title": "Playing Pilgrims" }, { "title": "Unwritten" }, { "title": "" }] })),
    )
    .await;
    let ids: Vec<String> = outline["chapters"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).collect();
    let one = "She read *The Tides* & slept.\n\n* * *\n\nMorning came **hard**.";
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{}", ids[0]), Some(json!({ "content": one }))).await;
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{}", ids[2]), Some(json!({ "content": "The end of it." }))).await;
    let (status, bytes) = call(&h.app, "GET", &format!("/api/books/{id}/export.docx"), None).await;
    assert_eq!(status, StatusCode::OK);
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap();
    let mut doc = String::new();
    zip.by_name("word/document.xml").unwrap().read_to_string(&mut doc).unwrap();
    assert!(doc.contains("about 100 words") && doc.contains("by Jo Bhaer"), "the title page");
    assert!(
        doc.contains(r#"<w:t xml:space="preserve">Chapter 2</w:t>"#),
        "an untitled chapter is numbered among the written ones: {}",
        &doc[doc.len().saturating_sub(900)..]
    );
    assert!(!doc.contains("Unwritten"), "only written chapters");
    assert!(doc.contains(r#"<w:t xml:space="preserve">#</w:t>"#) && doc.contains(r#"<w:t xml:space="preserve">END</w:t>"#));
    let mut header = String::new();
    zip.by_name("word/header1.xml").unwrap().read_to_string(&mut header).unwrap();
    assert!(header.contains("Bhaer / LITTLE MEN / ") && header.contains("PAGE"), "{header}");

    let (status, body) = raw(&h.app, "POST", "/api/import?name=atlas.docx", Body::from(bytes)).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let imported: Value = serde_json::from_slice(&body).unwrap();
    let new_id = imported["books"][0]["id"].as_str().unwrap();
    let book = json_call(&h.app, "GET", &format!("/api/books/{new_id}"), None).await;
    assert_eq!(book["meta"]["title"], "Little Men");
    assert_eq!(book["meta"]["author"], "Jo Bhaer");
    let chapters = book["outline"]["chapters"].as_array().unwrap();
    let titles: Vec<&str> = chapters.iter().map(|c| c["title"].as_str().unwrap()).collect();
    assert_eq!(&titles[..2], ["Playing Pilgrims", "Chapter 2"], "{titles:?}");
    assert!(chapters[0]["content"].as_str().unwrap().starts_with("She read *The Tides* & slept."), "{}", chapters[0]["content"]);
}

/// Milestones mark the book as it is, to compare with later; a deadline is
/// set without stamping the book as worked on.
#[tokio::test]
async fn milestones_mark_the_book_and_a_deadline_is_not_an_edit() {
    let h = harness(None);
    let (id, ch) = seeded(&h).await;
    let (status, _) = call(&h.app, "POST", &format!("/api/books/{id}/milestones"), Some(json!({ "name": " " }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let m = json_call(&h.app, "POST", &format!("/api/books/{id}/milestones"), Some(json!({ "name": "First draft" }))).await["milestone"]
        .clone();
    assert_eq!(m["words"], 7);
    assert_eq!(m["chapters"], json!([{ "id": ch, "title": "Storm", "words": 7 }]));
    let list = json_call(&h.app, "GET", &format!("/api/books/{id}/milestones"), None).await;
    assert_eq!(list["milestones"][0]["name"], "First draft");
    json_call(&h.app, "DELETE", &format!("/api/books/{id}/milestones/{}", m["id"].as_str().unwrap()), None).await;
    assert_eq!(json_call(&h.app, "GET", &format!("/api/books/{id}/milestones"), None).await["milestones"], json!([]));

    let before = json_call(&h.app, "GET", &format!("/api/books/{id}"), None).await["meta"]["updatedAt"].clone();
    let meta =
        json_call(&h.app, "PATCH", &format!("/api/books/{id}/meta"), Some(json!({ "deadline": { "words": 80000, "by": "2027-03-01" } })))
            .await;
    assert_eq!(meta["deadline"]["words"], 80000);
    assert_eq!(meta["updatedAt"], before);
}

/// A book in another language: the model is told so in the system message,
/// and the EPUB says so. The prompts themselves stay in English.
#[tokio::test]
async fn a_book_in_greek_is_written_and_exported_in_greek() {
    let (host, seen) = fake_ollama(vec![]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    json_call(&h.app, "PATCH", &format!("/api/books/{id}/meta"), Some(json!({ "language": "el" }))).await;

    let (st, _) =
        call(&h.app, "POST", &format!("/api/books/{id}/write"), Some(json!({ "model": "fake:1b", "action": "continue", "chapterId": ch })))
            .await;
    assert_eq!(st, StatusCode::OK);
    call(&h.app, "POST", &format!("/api/books/{id}/plan/next-question"), Some(json!({ "model": "fake:1b", "messages": [] }))).await;
    let reqs = seen.lock().unwrap().clone();
    let sys = reqs[0]["messages"][0]["content"].as_str().unwrap();
    assert!(sys.contains("Point of view: First person."), "the prompt itself is unchanged");
    assert!(sys.contains("The book is written in Greek. Write everything in Greek"), "{sys}");
    assert!(!sys.contains("JSON field names"), "prose has no JSON");
    let asked = reqs.iter().skip(1).find(|r| r["format"].is_object()).expect("a JSON call");
    let sys = asked["messages"][0]["content"].as_str().unwrap();
    assert!(sys.contains("in Greek") && sys.contains("JSON field names exactly as given"), "{sys}");

    let (_, epub) = call(&h.app, "GET", &format!("/api/books/{id}/export.epub"), None).await;
    let mut z = zip::ZipArchive::new(Cursor::new(epub)).unwrap();
    let (mut opf, mut chap) = (String::new(), String::new());
    z.by_name("OEBPS/content.opf").unwrap().read_to_string(&mut opf).unwrap();
    z.by_name("OEBPS/chap-1.xhtml").unwrap().read_to_string(&mut chap).unwrap();
    assert!(opf.contains("<dc:language>el</dc:language>"));
    assert!(chap.contains(" lang=\"el\">"), "{chap}");
}

/// A check that runs out of room doesn't lose the pieces: they come back
/// marked unchecked, and aren't kept, so the next time checks again.
#[tokio::test]
async fn a_kit_whose_check_fails_keeps_its_pieces() {
    let long = |s: &str| json!({ "text": format!("{s} {}", "The tide turns. ".repeat(80)) });
    let cut_off =
        json!({ "ollama": { "message": { "role": "assistant", "content": "{\"facts\":[\"Jo" }, "done": true, "done_reason": "length" } });
    let (host, seen) = fake_ollama(vec![long("Jo flees."), long("One storm."), long("Jo has one night."), cut_off]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let outline =
        json!({ "chapters": [{ "id": ch, "title": "Storm", "summary": "Jo waits." }, { "title": "Door", "summary": "It opens." }] });
    json_call(&h.app, "PUT", &format!("/api/books/{id}/outline"), Some(outline)).await;
    let path = format!("/api/books/{id}/kit");
    let (_, out) = job(&h.app, &path, json!({ "model": "fake:1b" })).await;
    let out = out.unwrap();
    assert_eq!(out["pieces"].as_array().unwrap().len(), 3);
    assert!(out["pieces"][0]["text"].as_str().unwrap().starts_with("Jo flees."));
    assert!(out["unchecked"].as_str().unwrap().contains("ran out of room"), "{}", out["unchecked"]);
    let before = seen.lock().unwrap().len();
    let _ = job(&h.app, &path, json!({ "model": "fake:1b" })).await;
    assert!(seen.lock().unwrap().len() > before, "not kept: written and checked again");
}

/// A plan read back with a single beat is asked for once more, and the
/// answer with more beats is the one offered.
#[tokio::test]
async fn a_chapter_plan_with_one_beat_is_asked_again() {
    let one = json!({ "summary": "Jo waits.", "beats": ["She waits"] });
    let three = json!({ "summary": "Jo waits; the door opens.", "beats": ["She waits", "The wind rises", "The door creaks open"] });
    let (host, seen) = fake_ollama(vec![one, three]).await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let out = json_call(&h.app, "POST", &format!("/api/books/{id}/chapters/{ch}/plan"), Some(json!({ "model": "fake:1b" }))).await;
    assert_eq!(out["beats"].as_array().unwrap().len(), 3);
    assert_eq!(out["summary"], "Jo waits; the door opens.");
    assert_eq!(seen.lock().unwrap().len(), 2);
}

/// A list cut short by a quote in the text (one direction, two rules) is
/// asked for once more, and the longer answer is the one given.
#[tokio::test]
async fn a_short_list_of_directions_or_rules_is_asked_again() {
    let (host, seen) = fake_ollama(vec![
        json!({ "directions": [{ "title": "The key", "what": "Beth has had it all along." }] }),
        json!({ "directions": [
            { "title": "The key", "what": "Beth has had it all along." },
            { "title": "Laurie comes home", "what": "He isn't alone." },
        ] }),
        json!({ "rules": [{ "rule": "Short sentences.", "example": "Jo waited." }] }),
        json!({ "rules": [
            { "rule": "Short sentences.", "example": "Jo waited." },
            { "rule": "Weather as mood.", "example": "" },
            { "rule": "Few adverbs.", "example": "" },
        ] }),
    ])
    .await;
    let h = harness(Some(host));
    let (id, ch) = seeded(&h).await;
    let out = json_call(&h.app, "POST", &format!("/api/books/{id}/what-if"), Some(json!({ "model": "fake:1b", "chapterId": ch }))).await;
    assert_eq!(out["directions"].as_array().unwrap().len(), 2);
    let text = (0..80).map(|i| format!("Jo waited. The tide turned {i} times.")).collect::<Vec<_>>().join("\n\n");
    json_call(&h.app, "PUT", &format!("/api/books/{id}/chapters/{ch}"), Some(json!({ "content": text }))).await;
    let (_, voice) = job(&h.app, &format!("/api/books/{id}/voice"), json!({ "model": "fake:1b" })).await;
    assert_eq!(voice.unwrap()["rules"].as_array().unwrap().len(), 3);
    assert_eq!(seen.lock().unwrap().len(), 4);
}
