//! File-based storage, one folder per book:
//!
//! ```text
//! books/<bookId>/
//!   book.json      meta (title, author, premise, POV, tense, kind, formatVersion)
//!   bible.json     characters, locations, lore, themes, style, runningSummary
//!   outline.json   { acts: [...], chapters: [{ id, title, summary, beats, actId, x, y }] }
//!   plan.json      the interview transcript
//!   notes.md       freeform project notes
//!   design.json    page design
//!   art.json       picture placements
//!   assets/        uploaded images and fonts + index.json manifest
//!   chapters/<chapterId>.md
//! ```
//!
//! JSON is handled as `serde_json::Value` on purpose: any field this build does
//! not know about (from a newer build, or added by hand) is carried through
//! untouched instead of being dropped by a typed struct.

mod assets;
mod books;
mod history;
mod records;
mod settings;

pub use settings::{default_settings, redact_settings};

use crate::domain::{Bible, Meta, Outline};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::future::join_all;
use rand::RngExt;
use serde_json::{Value, json};
use tokio::fs;
use tokio::sync::{Mutex, OwnedMutexGuard, RwLock};

use crate::design::{DEFAULT_DESIGN, normalize_art, normalize_design, preset_design};
use crate::domain::structure;
use crate::format;
use crate::json::{arr_ref, clip, or, overlay, s, str_or};
use crate::{Error, Result};

fn base36(mut n: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(D[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

/// Ids look like `<prefix>-<time36>-<rand5>`.
pub fn new_id(prefix: &str) -> String {
    let t = base36(chrono::Utc::now().timestamp_millis() as u64);
    let mut rng = rand::rng();
    let r: String = (0..5).map(|_| base36(rng.random_range(0..36))).collect();
    format!("{prefix}-{t}-{r}")
}

/// How long a deleted book can be brought back.
pub const TRASH_DAYS: i64 = 30;

/// Move a folder, copying it across when it's on another drive.
async fn move_dir(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).await?;
    }
    match fs::rename(from, to).await {
        Ok(()) => return Ok(()),
        // Only a move to another disk is done by copying; anything else (a
        // folder already there, above all) must not merge two books.
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {}
        Err(e) => return Err(e.into()),
    }
    if fs::try_exists(to).await.unwrap_or(true) {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} is already there.", to.display())).into());
    }
    let (from, to) = (from.to_path_buf(), to.to_path_buf());
    tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        fn copy(a: &Path, b: &Path) -> std::io::Result<()> {
            std::fs::create_dir_all(b)?;
            for e in std::fs::read_dir(a)? {
                let e = e?;
                let target = b.join(e.file_name());
                if e.file_type()?.is_dir() { copy(&e.path(), &target)? } else { std::fs::copy(e.path(), target).map(|_| ())? }
            }
            Ok(())
        }
        copy(&from, &to)?;
        std::fs::remove_dir_all(&from)
    })
    .await??;
    Ok(())
}

pub(crate) fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// Characters allowed in ids. Ids become path segments, so no separators or
/// dots.
pub fn is_id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && id.chars().all(is_id_char)
}

#[cfg(test)]
#[test]
fn a_path_from_a_bad_id_stays_in_the_books_folder() {
    let store = Store::new(PathBuf::from("/books"), PathBuf::from("/settings.json"));
    assert_eq!(store.book_dir("book-1"), PathBuf::from("/books/book-1"));
    for bad in ["../../etc", "..", "", "a/b", "/etc"] {
        assert_eq!(store.book_dir(bad), PathBuf::from("/books/.not-a-book"), "{bad}");
    }
}

pub(crate) fn check_id(id: &str) -> Result<()> {
    if valid_id(id) { Ok(()) } else { Err(Error::BadRequest(format!("invalid id: {id}"))) }
}

/// Colours an act can take, in the order new acts are given them. The UI
/// maps them onto theme colours.
pub const ACT_COLORS: [&str; 5] = ["violet", "teal", "green", "gold", "amber"];

pub(crate) fn default_acts() -> Value {
    let subtitles = ["Setup", "Complication", "Escalation", "Resolution"];
    let roman = ["I", "II", "III", "IV"];
    Value::Array(
        (0..4)
            .map(|i| json!({ "id": format!("act-{}", i + 1), "title": format!("Act {}", roman[i]), "subtitle": subtitles[i], "color": ACT_COLORS[i] }))
            .collect(),
    )
}

fn empty_bible() -> Value {
    json!({
        "characters": [], "locations": [], "lore": [], "themes": [], "timeline": [],
        "styleGuide": "", "tone": "", "runningSummary": "",
        "visualStyle": "", "palette": [], "refrain": "",
    })
}

pub(crate) async fn read_json(p: &Path) -> Option<Value> {
    let text = fs::read_to_string(p).await.ok()?;
    serde_json::from_str(&text).ok()
}

/// Write via a temp file and rename, so a crash mid-save never leaves half a
/// file behind. Returns the [version] of what was written.
pub async fn write_atomic(p: &Path, bytes: &[u8]) -> Result<String> {
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir).await?;
    }
    let tmp = p.with_extension(format!("tmp-{}", rand::rng().random::<u32>()));
    fs::write(&tmp, bytes).await?;
    fs::rename(&tmp, p).await?;
    Ok(version(bytes))
}

pub async fn write_json(p: &Path, v: &Value) -> Result<String> {
    write_atomic(p, serde_json::to_string_pretty(v)?.as_bytes()).await
}

/// A file's version: a hash of its bytes (FNV-1a), so it needs no stored
/// state, survives restarts and changes whoever writes the file. A missing
/// file has the version of an empty one.
pub fn version(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

/// A file in a book folder that the author edits and that saves check for
/// edits made elsewhere (another tab, device or program).
#[derive(Clone, Copy, Debug)]
pub enum Res<'a> {
    Doc(Doc),
    Notes,
    Chapter(&'a str),
}

impl Res<'_> {
    /// The file a `versions` key names.
    pub fn parse(key: &str) -> Option<Res<'_>> {
        if key == "notes" {
            return Some(Res::Notes);
        }
        if let Some(ch) = key.strip_prefix("chapters/") {
            return valid_id(ch).then_some(Res::Chapter(ch));
        }
        Doc::ALL.into_iter().find(|d| d.name() == key).map(Res::Doc)
    }

    /// Its key in a book's `versions` map.
    pub fn key(self) -> String {
        match self {
            Res::Doc(doc) => doc.name().to_string(),
            Res::Notes => "notes".into(),
            Res::Chapter(id) => format!("{}/{id}", files::CHAPTERS),
        }
    }
}

/// Normalise outline.json (see
/// [`Outline::normalized`]).
pub(crate) fn normalize_outline(outline: &Value) -> Value {
    Outline::read(outline).normalized().to_value()
}

/// File and folder names inside a book folder that code outside [`Doc`]
/// needs. They are part of the book format and must not change.
pub mod files {
    pub const META: &str = "book.json";
    pub const NOTES: &str = "notes.md";
    pub const CHAPTERS: &str = "chapters";
    pub const ASSETS: &str = "assets";
    /// Earlier drafts of each chapter's prose, a folder per chapter. Local to
    /// this app, like the history, so exports leave it out.
    pub const DRAFTS: &str = "drafts";
    /// The last continuity check of each chapter. Local to this app: the
    /// model's notes on a draft, not the book, so exports leave it out.
    pub const CONTINUITY: &str = "continuity.json";
    /// Named states of the book ("First draft done"): each chapter's title
    /// and length then, to compare with later. The author's own record, so
    /// it travels with the book.
    pub const MILESTONES: &str = "milestones.json";
    /// Snapshots taken before structural changes (see [`super::Tx::remember`]).
    /// Local to this computer: exports leave it out.
    pub const HISTORY: &str = "history";
    /// Finished model results (continuity, arcs and the like), kept so that
    /// reading unchanged text again costs nothing. Local to this app and
    /// easily made again, so exports leave it out.
    pub const RESULTS: &str = "results";
}

/// How many snapshots a book keeps.
const HISTORY_KEEP: usize = 10;

/// Drafts kept of each chapter.
const DRAFTS_KEEP: usize = 20;

/// Model results kept for each book, the newest first.
const RESULTS_KEEP: usize = 200;

/// The JSON documents in a book folder (other than book.json, which only the
/// transaction touches), each with its file, the value a missing file reads
/// as, and the normalisation applied on read and write.
#[derive(Clone, Copy, Debug)]
pub enum Doc {
    Bible,
    Outline,
    Plan,
    Design,
    Art,
}

impl Doc {
    pub const ALL: [Doc; 5] = [Doc::Bible, Doc::Outline, Doc::Plan, Doc::Design, Doc::Art];

    pub fn name(self) -> &'static str {
        self.file().trim_end_matches(".json")
    }

    fn file(self) -> &'static str {
        match self {
            Doc::Bible => "bible.json",
            Doc::Outline => "outline.json",
            Doc::Plan => "plan.json",
            Doc::Design => "design.json",
            Doc::Art => "art.json",
        }
    }

    fn fallback(self) -> Value {
        match self {
            Doc::Bible => empty_bible(),
            Doc::Outline => json!({ "acts": default_acts(), "chapters": [] }),
            Doc::Plan => json!({ "messages": [], "suggested": null }),
            Doc::Design => DEFAULT_DESIGN.clone(),
            Doc::Art => json!({ "placements": [] }),
        }
    }

    /// Validate a document before saving it. The bible
    /// is free-form and passes through.
    pub fn normalize(self, v: Value) -> Value {
        match self {
            Doc::Bible => v,
            Doc::Outline => normalize_outline(&v),
            Doc::Plan if v.is_object() => v,
            Doc::Plan => self.fallback(),
            Doc::Design => normalize_design(&v),
            Doc::Art => normalize_art(&v),
        }
    }
}

/// Supported asset types and their file extensions. The EPUB exporter reads
/// the same table, so the two can't disagree about formats.
pub const EXT_BY_MIME: &[(&str, &str)] = &[
    ("image/png", ".png"),
    ("image/jpeg", ".jpg"),
    ("image/webp", ".webp"),
    ("image/gif", ".gif"),
    ("image/svg+xml", ".svg"),
    ("image/avif", ".avif"),
    ("font/woff2", ".woff2"),
    ("font/woff", ".woff"),
    ("font/ttf", ".ttf"),
    ("font/otf", ".otf"),
    ("application/font-woff", ".woff"),
    ("application/x-font-ttf", ".ttf"),
    ("application/x-font-otf", ".otf"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    Image,
    Font,
}

pub struct NewAsset<'a> {
    pub name: &'a str,
    pub kind: AssetKind,
    pub mime: &'a str,
    pub bytes: &'a [u8],
    pub w: Option<f64>,
    pub h: Option<f64>,
}

/// An open book: holds that book's lock and its current (migrated) meta.
/// Several documents can be read and written through it; [`Tx::commit`]
/// bumps `updatedAt` once at the end.
pub struct Tx<'a> {
    store: &'a Store,
    id: String,
    pub meta: Value,
    /// The new version of each file written so far, by [`Res::key`].
    pub written: serde_json::Map<String, Value>,
    /// What this change is remembering, when it can be undone.
    snapshot: Option<Snapshot>,
    _guard: OwnedMutexGuard<()>,
}

/// The state of the book before a structural change: the outline, plus
/// each other file as it was before the change first wrote it.
struct Snapshot {
    id: String,
    label: String,
    before: serde_json::Map<String, Value>,
}

impl Tx<'_> {
    pub async fn read(&self, doc: Doc) -> Value {
        self.store.read_doc(&self.id, doc).await
    }

    /// Refuse to go on if `res` changed since the author loaded `base`. With
    /// no base there is nothing to compare, and the write goes ahead.
    pub async fn check(&self, res: Res<'_>, base: Option<&str>) -> Result<()> {
        let Some(base) = base else { return Ok(()) };
        let bytes = fs::read(self.store.res_path(&self.id, res)).await.unwrap_or_default();
        if version(&bytes) == base {
            return Ok(());
        }
        let current = match res {
            Res::Doc(doc) => doc.normalize(serde_json::from_slice(&bytes).unwrap_or_else(|_| doc.fallback())),
            Res::Notes | Res::Chapter(_) => json!(String::from_utf8_lossy(&bytes)),
        };
        Err(Error::Conflict { version: version(&bytes), current })
    }

    /// Make this change undoable: the outline is kept as it is now, and every
    /// other file as it is just before this change first writes it. Saved on
    /// [`Tx::commit`]; returns the snapshot's id.
    pub async fn remember(&mut self, label: &str) -> String {
        let id = new_id("snap");
        let mut before = serde_json::Map::new();
        before.insert(Res::Doc(Doc::Outline).key(), self.read(Doc::Outline).await);
        self.snapshot = Some(Snapshot { id: id.clone(), label: clip(label, 120), before });
        id
    }

    /// Keep `res` as it is now in the snapshot, if one is being taken and it
    /// isn't kept already.
    async fn keep(&mut self, res: Res<'_>) {
        let key = res.key();
        if self.snapshot.as_ref().is_none_or(|s| s.before.contains_key(&key)) {
            return;
        }
        let now = match res {
            Res::Doc(doc) => self.read(doc).await,
            Res::Notes | Res::Chapter(_) => {
                json!(fs::read_to_string(self.store.res_path(&self.id, res)).await.unwrap_or_default())
            }
        };
        if let Some(s) = self.snapshot.as_mut() {
            s.before.insert(key, now);
        }
    }

    pub async fn write(&mut self, doc: Doc, v: Value) -> Result<Value> {
        self.keep(Res::Doc(doc)).await;
        let v = doc.normalize(v);
        let ver = write_json(&self.store.path(&self.id, doc), &v).await?;
        self.written.insert(Res::Doc(doc).key(), json!(ver));
        Ok(v)
    }

    pub async fn write_chapter(&mut self, chapter_id: &str, content: &str) -> Result<()> {
        check_id(chapter_id)?;
        self.keep(Res::Chapter(chapter_id)).await;
        let ver = write_atomic(&self.store.chapter_path(&self.id, chapter_id), content.as_bytes()).await?;
        self.written.insert(Res::Chapter(chapter_id).key(), json!(ver));
        Ok(())
    }

    pub async fn write_notes(&mut self, notes: &str) -> Result<()> {
        self.keep(Res::Notes).await;
        let ver = write_atomic(&self.store.res_path(&self.id, Res::Notes), notes.as_bytes()).await?;
        self.written.insert(Res::Notes.key(), json!(ver));
        Ok(())
    }

    /// Delete a chapter's prose file.
    pub async fn remove_chapter(&mut self, chapter_id: &str) -> Result<()> {
        check_id(chapter_id)?;
        self.keep(Res::Chapter(chapter_id)).await;
        match fs::remove_file(self.store.chapter_path(&self.id, chapter_id)).await {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
        self.written.insert(Res::Chapter(chapter_id).key(), json!(version(&[])));
        Ok(())
    }

    /// The new version of `res`, once written.
    fn version_of(&self, res: Res<'_>) -> String {
        self.written.get(&res.key()).and_then(Value::as_str).unwrap_or_default().to_string()
    }

    /// Merge fields into book.json; written by [`Tx::commit`].
    pub fn patch_meta(&mut self, patch: &Value) {
        let keep_id = self.meta["id"].clone();
        if let (Some(m), Some(p)) = (self.meta.as_object_mut(), patch.as_object()) {
            m.extend(p.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        self.meta["id"] = keep_id;
        self.meta["formatVersion"] = json!(format::CURRENT);
    }

    pub async fn commit(self) -> Result<Value> {
        self.commit_as(true).await
    }

    /// Commit, stamping the book as edited only when `edited`: labelling a
    /// book in the library isn't working on it.
    pub async fn commit_as(mut self, edited: bool) -> Result<Value> {
        if let Some(snap) = self.snapshot.take() {
            self.store.save_snapshot(&self.id, snap, &self.written).await?;
        }
        if edited {
            self.meta["updatedAt"] = json!(now_iso());
        }
        write_json(&self.store.meta_path(&self.id), &self.meta).await?;
        Ok(self.meta)
    }
}

pub struct Store {
    pub books_dir: PathBuf,
    pub settings_path: PathBuf,
    /// One lock per book, so saves to one book never wait on another.
    locks: std::sync::Mutex<HashMap<String, Arc<Mutex<()>>>>,
    settings: RwLock<Option<Value>>,
    /// One writer at a time for the writing log.
    log: Mutex<()>,
}

impl Store {
    pub fn new(books_dir: PathBuf, settings_path: PathBuf) -> Self {
        Self { books_dir, settings_path, locks: Default::default(), settings: RwLock::new(None), log: Mutex::new(()) }
    }

    /// A book's folder. Every path into a book starts here, so this is where
    /// an id is checked for reads too: one that isn't an id (`..%2F..`, say,
    /// decoded by the router) names a folder no book can have, inside the
    /// books folder, and reads find nothing. Writes refuse it outright.
    pub fn book_dir(&self, id: &str) -> PathBuf {
        if valid_id(id) { self.books_dir.join(id) } else { self.books_dir.join(".not-a-book") }
    }

    fn meta_path(&self, id: &str) -> PathBuf {
        self.book_dir(id).join(files::META)
    }

    /// Whether the book is there, for code already holding its lock: unlike
    /// `meta`, it never migrates, which would take the lock again.
    pub(super) async fn present(&self, id: &str) -> Result<()> {
        check_id(id)?;
        match fs::try_exists(self.meta_path(id)).await {
            Ok(true) => Ok(()),
            _ => Err(Error::NotFound("book not found".into())),
        }
    }

    fn path(&self, id: &str, doc: Doc) -> PathBuf {
        self.book_dir(id).join(doc.file())
    }

    fn chapter_path(&self, id: &str, chapter_id: &str) -> PathBuf {
        self.book_dir(id).join(files::CHAPTERS).join(format!("{chapter_id}.md"))
    }

    fn res_path(&self, id: &str, res: Res<'_>) -> PathBuf {
        match res {
            Res::Doc(doc) => self.path(id, doc),
            Res::Notes => self.book_dir(id).join(files::NOTES),
            Res::Chapter(ch) => self.chapter_path(id, ch),
        }
    }

    /// The current version of every file the author edits, by [`Res::key`]:
    /// each document, the notes, and every chapter in the outline.
    pub async fn versions(&self, id: &str) -> Result<Value> {
        check_id(id)?;
        let outline = self.read_doc(id, Doc::Outline).await;
        let chapters: Vec<String> = arr_ref(&outline, "chapters").iter().map(|c| s(c, "id")).filter(|c| valid_id(c)).collect();
        let res = Doc::ALL.into_iter().map(Res::Doc).chain([Res::Notes]).chain(chapters.iter().map(|c| Res::Chapter(c)));
        let found = join_all(res.map(|r| async move {
            let bytes = fs::read(self.res_path(id, r)).await.unwrap_or_default();
            (r.key(), json!(version(&bytes)))
        }))
        .await;
        Ok(Value::Object(found.into_iter().collect()))
    }

    fn assets_dir(&self, id: &str) -> PathBuf {
        self.book_dir(id).join(files::ASSETS)
    }

    async fn lock(&self, id: &str) -> OwnedMutexGuard<()> {
        let m = self.locks.lock().unwrap().entry(id.to_string()).or_default().clone();
        m.lock_owned().await
    }

    /// Read one document, falling back to its default when missing or broken.
    pub async fn read_doc(&self, id: &str, doc: Doc) -> Value {
        read_json(&self.path(id, doc)).await.unwrap_or_else(|| doc.fallback())
    }

    /// The book's bible, typed.
    pub async fn bible(&self, id: &str) -> Bible {
        Bible::read(&self.read_doc(id, Doc::Bible).await)
    }

    /// The book's outline, typed.
    pub async fn outline(&self, id: &str) -> Outline {
        Outline::read(&self.read_doc(id, Doc::Outline).await)
    }

    /// The single gate for changing a book: checks the id, takes the book's
    /// lock, reads book.json and brings the folder up to the current format.
    pub async fn begin(&self, id: &str) -> Result<Tx<'_>> {
        check_id(id)?;
        let guard = self.lock(id).await;
        let mut meta = read_json(&self.meta_path(id)).await.ok_or_else(|| Error::NotFound("book not found".into()))?;
        if format::version_of(&meta) < format::CURRENT {
            self.migrate(id, &mut meta).await?;
        }
        Ok(Tx { store: self, id: id.to_string(), meta, written: Default::default(), snapshot: None, _guard: guard })
    }

    /// The book's meta, migrated first if it's from an older build. Reads
    /// don't lock unless the book needs migrating.
    pub async fn meta(&self, id: &str) -> Result<Meta> {
        check_id(id)?;
        match read_json(&self.meta_path(id)).await {
            None => Err(Error::NotFound("book not found".into())),
            Some(m) if format::version_of(&m) >= format::CURRENT => Ok(Meta::read(&m)),
            Some(_) => Ok(Meta::read(&self.begin(id).await?.meta)),
        }
    }

    async fn migrate(&self, id: &str, meta: &mut Value) -> Result<()> {
        if format::version_of(meta) < 1 {
            // v0 -> v1: fill meta defaults, normalise outline.json, create any
            // missing bible.json / plan.json / chapters/.
            format::apply_meta_defaults(meta);
            let outline = self.read_doc(id, Doc::Outline).await;
            write_json(&self.path(id, Doc::Outline), &normalize_outline(&outline)).await?;
            for doc in [Doc::Bible, Doc::Plan] {
                if read_json(&self.path(id, doc)).await.is_none() {
                    write_json(&self.path(id, doc), &doc.fallback()).await?;
                }
            }
            fs::create_dir_all(self.book_dir(id).join(files::CHAPTERS)).await?;
        }
        // The folder name is the id every API call uses, so the two must agree.
        meta["id"] = json!(id);
        meta["formatVersion"] = json!(format::CURRENT);
        write_json(&self.meta_path(id), meta).await?;
        Ok(())
    }

    pub async fn update_meta(&self, id: &str, patch: &Value) -> Result<Value> {
        let mut tx = self.begin(id).await?;
        tx.patch_meta(patch);
        // Labelling a book or setting its deadline isn't working on it.
        let labels_only = patch.as_object().is_some_and(|p| p.keys().all(|k| k == "tags" || k == "deadline"));
        tx.commit_as(!labels_only).await
    }

    /// A document, normalised.
    pub async fn get_doc(&self, id: &str, doc: Doc) -> Result<Value> {
        check_id(id)?;
        Ok(doc.normalize(self.read_doc(id, doc).await))
    }

    /// Replace a document (normalised) unless it changed since `base`.
    /// Returns what was stored and its new version.
    pub async fn save_doc(&self, id: &str, doc: Doc, v: Value, base: Option<&str>) -> Result<(Value, String)> {
        let mut tx = self.begin(id).await?;
        tx.check(Res::Doc(doc), base).await?;
        let v = tx.write(doc, v).await?;
        let ver = tx.version_of(Res::Doc(doc));
        tx.commit().await?;
        Ok((v, ver))
    }

    /// Merge top-level fields into a document, so a background writer (the
    /// running summary) never replaces fields the author is editing.
    pub async fn patch_doc(&self, id: &str, doc: Doc, patch: &Value, base: Option<&str>) -> Result<(Value, String)> {
        let mut tx = self.begin(id).await?;
        tx.check(Res::Doc(doc), base).await?;
        let v = tx.write(doc, overlay(&tx.read(doc).await, Some(patch))).await?;
        let ver = tx.version_of(Res::Doc(doc));
        tx.commit().await?;
        Ok((v, ver))
    }

    /// Save the notes unless they changed since `base`; returns the new version.
    pub async fn save_notes(&self, id: &str, notes: &str, base: Option<&str>) -> Result<String> {
        let mut tx = self.begin(id).await?;
        tx.check(Res::Notes, base).await?;
        tx.write_notes(notes).await?;
        let ver = tx.version_of(Res::Notes);
        tx.commit().await?;
        Ok(ver)
    }

    /// Save a chapter's prose unless it changed since `base`; returns the new version.
    pub async fn save_chapter(&self, id: &str, chapter_id: &str, content: &str, base: Option<&str>) -> Result<String> {
        let mut tx = self.begin(id).await?;
        check_id(chapter_id)?;
        tx.check(Res::Chapter(chapter_id), base).await?;
        // A draft of what's there now, every so often and before a big change.
        let before = self.read_chapter(id, chapter_id).await;
        if self.draft_due(id, chapter_id, &before, content).await {
            self.write_draft(id, chapter_id, &before, "Earlier").await?;
        }
        tx.write_chapter(chapter_id, content).await?;
        let ver = tx.version_of(Res::Chapter(chapter_id));
        tx.commit().await?;
        let gained = crate::domain::structure::word_count(content).saturating_sub(crate::domain::structure::word_count(&before));
        if gained > 0 {
            // The book is saved either way; a log that can't be written isn't worth failing the save over.
            if let Err(e) = self.log_words(gained).await {
                tracing::warn!("couldn't update the writing log: {e}");
            }
        }
        Ok(ver)
    }

    pub async fn read_chapter(&self, id: &str, chapter_id: &str) -> String {
        if !valid_id(chapter_id) {
            return String::new();
        }
        fs::read_to_string(self.chapter_path(id, chapter_id)).await.unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_reject_traversal() {
        assert!(valid_id("book-abc-12345"));
        assert!(!valid_id("../etc"));
        assert!(!valid_id("a/b"));
        assert!(!valid_id(""));
    }

    #[test]
    fn outline_keeps_unknown_fields_and_drops_content() {
        let o = normalize_outline(&json!({ "chapters": [{ "id": "ch-1", "title": "A", "content": "x", "mood": "grim" }] }));
        let c = &o["chapters"][0];
        assert_eq!(c["mood"], "grim");
        assert!(c.get("content").is_none());
        assert_eq!(c["actId"], "act-1");
        assert_eq!(o["acts"].as_array().unwrap().len(), 4);
    }
}
