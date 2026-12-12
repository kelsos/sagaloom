//! Automatic backups: each book's folder zipped (the same zip as an export,
//! so a backup imports anywhere) into a folder the author chooses, at most
//! once per `everyHours` and only when the book changed since its last
//! backup, keeping the newest `keep` of each.
//!
//! What was backed up when is kept in the backup folder itself, so a
//! restored machine or a second install picks up where it left off.

use crate::domain::Settings;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use tokio::fs;

use crate::json::s;
use crate::store::{Store, read_json, write_json};
use crate::{Error, Result, io::archive};

const RECORD: &str = ".sagaloom-backups.json";

/// The backup settings: the folder (none means off), how many to keep per
/// book, and how often a changed book is backed up.
pub fn settings(all: &Settings) -> (Option<PathBuf>, usize, i64) {
    let b = &all.backup;
    let folder = b.folder.trim();
    let folder = (!folder.is_empty()).then(|| PathBuf::from(folder));
    (folder, b.keep.clamp(1, 100) as usize, b.every_hours.clamp(1, 24 * 30) as i64)
}

/// A file-name-safe stem from a title.
fn stem(title: &str) -> String {
    let safe: String = title.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    let safe = safe.trim_matches('_');
    if safe.is_empty() { "book".into() } else { safe.chars().take(60).collect() }
}

/// Back up every book that changed since its last backup, if that backup
/// is older than the interval (or `now` is set: the author asked). Returns
/// what was written.
pub async fn run(store: &Store, now: bool) -> Result<Value> {
    let (Some(folder), keep, hours) = settings(&store.settings().await) else {
        return Err(Error::BadRequest("Choose a folder for backups first.".into()));
    };
    if !folder.is_absolute() {
        return Err(Error::BadRequest("The backup folder must be a full path, like /home/you/Backups.".into()));
    }
    fs::create_dir_all(&folder).await?;
    let record_path = folder.join(RECORD);
    let mut record = read_json(&record_path).await.unwrap_or(json!({}));
    let due_after = chrono::Utc::now() - chrono::Duration::hours(hours);
    let mut written = Vec::new();
    for book in store.list_books().await? {
        let id = s(&book, "id");
        let updated = s(&book, "updatedAt");
        let last = &record[&id];
        let changed = s(last, "updatedAt") != updated;
        let due = now || chrono::DateTime::parse_from_rfc3339(&s(last, "at")).map_or(true, |at| at < due_after);
        if !changed || !due {
            continue;
        }
        let zip = archive::export_book(store, &id).await?;
        let dir = folder.join(format!("{}_{id}", stem(&s(&book, "title"))));
        fs::create_dir_all(&dir).await?;
        let file = dir.join(format!("{}.sagaloom.zip", chrono::Utc::now().format("%Y-%m-%d_%H%M%S")));
        fs::write(&file, zip).await?;
        prune(&dir, keep).await?;
        record[&id] = json!({ "updatedAt": updated, "at": chrono::Utc::now().to_rfc3339(), "file": file.to_string_lossy() });
        written.push(json!({ "id": id, "title": s(&book, "title"), "file": file.to_string_lossy() }));
    }
    write_json(&record_path, &record).await?;
    Ok(json!({ "folder": folder.to_string_lossy(), "written": written }))
}

/// Keep only the newest `keep` backups in a book's folder (names sort by date).
async fn prune(dir: &Path, keep: usize) -> Result<()> {
    let mut zips = Vec::new();
    let mut rd = fs::read_dir(dir).await?;
    while let Some(e) = rd.next_entry().await? {
        let name = e.file_name().to_string_lossy().to_string();
        if name.ends_with(".sagaloom.zip") {
            zips.push(e.path());
        }
    }
    zips.sort();
    let extra = zips.len().saturating_sub(keep);
    for old in zips.into_iter().take(extra) {
        fs::remove_file(old).await?;
    }
    Ok(())
}

/// Look for due backups every hour, for as long as the app runs. Failures
/// are logged, not fatal: a backup folder on an unplugged drive shouldn't
/// stop the writing.
pub async fn keep(store: Arc<Store>) {
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
    loop {
        tick.tick().await;
        if settings(&store.settings().await).0.is_none() {
            continue;
        }
        if let Err(e) = run(&store, false).await {
            tracing::warn!("backup failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_become_safe_folder_names() {
        assert_eq!(stem("The Low Light: Part 1/2"), "The_Low_Light__Part_1_2");
        assert_eq!(stem("???"), "book");
        assert_eq!(stem("Brontë"), "Brontë");
    }

    #[test]
    fn settings_have_sane_bounds() {
        assert_eq!(settings(&Settings::default()), (None, 7, 24));
        let (f, keep, hours) = settings(&Settings::from_value(&json!({ "backup": { "folder": " /b ", "keep": 0, "everyHours": 0 } })));
        assert_eq!((f.unwrap(), keep, hours), (PathBuf::from("/b"), 1, 1));
    }
}
