//! Moving books in and out as zip files.
//!
//! An export is the book folder zipped as-is under `<bookId>/`. Import accepts
//! any zip with one or more `book.json` files in it (a single exported book,
//! or a whole `books/` folder zipped up), gives each book a fresh id if
//! its id is already taken, and migrates it to the current format.

use std::io::{Cursor, Read};

use bytes::Bytes;
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};
use zip::ZipArchive;
use zip::write::{SimpleFileOptions, ZipWriter};

use crate::store::{self, EXT_BY_MIME, Store, files, new_id, valid_id, write_atomic};
use crate::{Error, Result};

/// Upper bound on what one import may unpack, as a guard against zip bombs.
const MAX_UNPACKED: u64 = 1 << 30;

/// Zip a book folder. Temp files from interrupted writes are skipped, and
/// already-compressed media is stored rather than deflated again. The walk
/// and the zip run on one blocking thread, streaming each file in.
pub async fn export_book(store: &Store, id: &str) -> Result<Vec<u8>> {
    store.meta(id).await?;
    let root = store.book_dir(id);
    let id = id.to_string();
    tokio::task::spawn_blocking(move || {
        let mut files = Vec::new();
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir)? {
                let p = e?.path();
                if p.is_dir() {
                    // Snapshots, drafts and model results are this app's own, not the book.
                    let local = [store::files::HISTORY, store::files::DRAFTS, store::files::RESULTS].map(std::ffi::OsStr::new);
                    if dir != root || !p.file_name().is_some_and(|n| local.contains(&n)) {
                        stack.push(p);
                    }
                } else {
                    let temporary = p.extension().is_some_and(|x| x.to_string_lossy().starts_with("tmp-"));
                    // Continuity notes are this app's own too.
                    let notes = dir == root && p.file_name() == Some(std::ffi::OsStr::new(store::files::CONTINUITY));
                    if temporary || notes {
                        continue;
                    }
                    files.push(p);
                }
            }
        }
        files.sort();
        let mut z = ZipWriter::new(Cursor::new(Vec::new()));
        for p in files {
            let rel = p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
            let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
            let media = EXT_BY_MIME.iter().any(|(_, e)| *e == ext);
            let method = if media { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
            z.start_file(format!("{id}/{rel}"), SimpleFileOptions::default().compression_method(method))?;
            std::io::copy(&mut std::fs::File::open(&p)?, &mut z)?;
        }
        Ok(z.finish()?.into_inner())
    })
    .await?
}

/// Reject absolute paths and `..` so an archive can't write outside the book.
fn safe_relative(p: &str) -> Option<PathBuf> {
    let path = Path::new(p);
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Import every book found in a zip. Returns the imported books' meta.
pub async fn import(store: &Store, bytes: Bytes) -> Result<Vec<Value>> {
    // Unpack in a blocking task: zip reading is synchronous.
    let books = tokio::task::spawn_blocking(move || unpack(bytes)).await??;
    if books.is_empty() {
        return Err(Error::BadRequest("No book.json found in that archive. Is it a Sagaloom book export?".into()));
    }
    let mut imported = Vec::new();
    for (original_id, files_in) in books {
        let mut meta: Value = files_in
            .iter()
            .find(|(p, _)| p == Path::new(files::META))
            .and_then(|(_, b)| serde_json::from_slice(b).ok())
            .ok_or_else(|| Error::BadRequest(format!("{original_id}: book.json is not valid JSON")))?;
        // Keep the id when it's free so re-importing a book folder keeps
        // the same identity; otherwise mint a new one.
        let wanted =
            meta["id"].as_str().filter(|i| valid_id(i)).map(String::from).or_else(|| valid_id(&original_id).then(|| original_id.clone()));
        let free = match &wanted {
            Some(w) => !tokio::fs::try_exists(store.book_dir(w)).await.unwrap_or(true),
            None => false,
        };
        let id = match wanted {
            Some(w) if free => w,
            _ => new_id("book"),
        };
        let dir = store.book_dir(&id);
        for (rel, data) in &files_in {
            write_atomic(&dir.join(rel), data).await?;
        }
        meta["id"] = json!(id);
        store::write_json(&dir.join(files::META), &meta).await?;
        // Opening it through the store migrates it to the current format.
        imported.push(store.update_meta(&id, &json!({})).await?);
    }
    Ok(imported)
}

type BookFiles = Vec<(PathBuf, Vec<u8>)>;

/// Group archive entries by the folder holding each book.json.
fn unpack(bytes: Bytes) -> Result<Vec<(String, BookFiles)>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    // (archive index, entry name); entries with unreadable names are skipped.
    let names: Vec<(usize, String)> =
        (0..zip.len()).filter_map(|i| zip.by_index(i).ok().and_then(|f| f.name().ok().map(|n| (i, n.to_string())))).collect();
    let roots: Vec<String> = names
        .iter()
        .map(|(_, n)| n)
        .filter(|n| !n.starts_with("__MACOSX/"))
        .filter_map(|n| n.strip_suffix(files::META).filter(|r| r.is_empty() || r.ends_with('/')).map(String::from))
        .collect();
    let mut total = 0u64;
    let mut out = Vec::new();
    for root in &roots {
        let original_id = root.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
        let mut book_files = Vec::new();
        for (i, name) in &names {
            let Some(rel) = name.strip_prefix(root.as_str()) else { continue };
            // An entry belongs to the deepest book folder that contains it.
            let deeper = roots.iter().any(|r| r.len() > root.len() && name.starts_with(r.as_str()));
            if rel.is_empty() || name.ends_with('/') || deeper {
                continue;
            }
            let Some(rel) = safe_relative(rel) else { continue };
            let mut f = zip.by_index(*i)?;
            // A size the archive declares is its word, not a promise: count
            // what is read, stop just past the limit, and reserve nothing.
            let mut data = Vec::new();
            (&mut f).take(MAX_UNPACKED - total + 1).read_to_end(&mut data)?;
            total += data.len() as u64;
            if total > MAX_UNPACKED {
                return Err(Error::BadRequest("Archive is too large to import.".into()));
            }
            book_files.push((rel, data));
        }
        out.push((original_id, book_files));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal() {
        assert!(safe_relative("../x").is_none());
        assert!(safe_relative("/etc/passwd").is_none());
        assert_eq!(safe_relative("chapters/a.md").unwrap(), PathBuf::from("chapters/a.md"));
    }
}
