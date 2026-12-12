//! Where the desktop app keeps things. Settings go in the OS config folder
//! and books in the data folder (on Linux `$XDG_CONFIG_HOME` and
//! `$XDG_DATA_HOME`, each with the app's identifier), unless the author has
//! chosen a books folder of their own, or `SAGALOOM_DATA` / `SAGALOOM_BOOKS`
//! say otherwise. A folder left by the app's old name is moved across once.

use std::path::{Path, PathBuf};

use sagaloom_core::{Config, HostMode, setting};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

/// The desktop's own choices, beside its settings: just the books folder.
const PREFS: &str = "desktop.json";

/// Where things are, for the Settings dialog.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Places {
    pub books: PathBuf,
    pub settings: PathBuf,
    /// Where books go unless a folder is chosen.
    pub default_books: PathBuf,
    /// Set by `SAGALOOM_DATA` or `SAGALOOM_BOOKS`, so not changeable here.
    pub from_env: bool,
}

fn prefs_path(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join(PREFS))
}

fn read_prefs(app: &AppHandle) -> Value {
    prefs_path(app)
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({}))
}

/// Where things are now.
pub fn places(app: &AppHandle) -> tauri::Result<Places> {
    let data = app.path().app_data_dir()?;
    let default_books = data.join("books");
    if setting("DATA").is_some() || setting("BOOKS").is_some() {
        let c = Config::from_env(&data, HostMode::Desktop);
        return Ok(Places { books: c.books_dir, settings: c.settings_path, default_books, from_env: true });
    }
    let chosen = read_prefs(app)["booksDir"].as_str().filter(|s| !s.trim().is_empty()).map(PathBuf::from);
    Ok(Places {
        books: chosen.unwrap_or_else(|| default_books.clone()),
        settings: app.path().app_config_dir()?.join("settings.json"),
        default_books,
        from_env: false,
    })
}

/// The core's configuration for these places.
pub fn config(app: &AppHandle) -> tauri::Result<Config> {
    let p = places(app)?;
    let mut c = Config::from_env(app.path().app_data_dir()?, HostMode::Desktop);
    c.books_dir = p.books;
    c.settings_path = p.settings;
    Ok(c)
}

/// Move a file or folder, copying it across when it's on another disk.
fn shift(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy(from, to)?;
    if from.is_dir() { std::fs::remove_dir_all(from) } else { std::fs::remove_file(from) }
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            copy(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Whether a folder is missing or empty.
fn empty(dir: &Path) -> bool {
    std::fs::read_dir(dir).map_or(true, |mut d| d.next().is_none())
}

/// Use `folder` for books from the next start: move the books there first
/// (`carry`), or just point at it (a folder that already has books). Refuses to move into a folder that
/// isn't empty, or to change anything set from the environment.
pub fn use_books_folder(app: &AppHandle, folder: &Path, carry: bool) -> Result<(), String> {
    let p = places(app).map_err(|e| e.to_string())?;
    if p.from_env {
        return Err("The books folder is set by SAGALOOM_DATA or SAGALOOM_BOOKS, so it can't be changed here.".into());
    }
    if folder == p.books {
        return Ok(());
    }
    if carry {
        if !empty(folder) {
            return Err("Pick an empty folder to move your books into.".into());
        }
        if p.books.is_dir() {
            let _ = std::fs::remove_dir(folder);
            shift(&p.books, folder).map_err(|e| format!("Couldn't move the books: {e}"))?;
        }
    }
    let prefs = prefs_path(app).map_err(|e| e.to_string())?;
    if let Some(dir) = prefs.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    // The default folder needs no entry.
    let value = if folder == p.default_books { json!({}) } else { json!({ "booksDir": folder }) };
    std::fs::write(prefs, serde_json::to_string_pretty(&value).unwrap()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifting_moves_a_folder_and_its_contents() {
        let root = std::env::temp_dir().join(format!("sagaloom-shift-{}", std::process::id()));
        let from = root.join("a/books");
        std::fs::create_dir_all(from.join("b1")).unwrap();
        std::fs::write(from.join("b1/book.json"), "{}").unwrap();
        let to = root.join("c/books");
        shift(&from, &to).unwrap();
        assert!(to.join("b1/book.json").is_file());
        assert!(!from.exists());
        assert!(empty(&root.join("missing")));
        std::fs::remove_dir_all(root).unwrap();
    }
}
