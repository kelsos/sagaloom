//! Edits to a book that span its files: deleting, splitting and merging
//! chapters (with the pictures placed in them), and renaming or replacing
//! text across the whole book. Each runs in one transaction of the
//! [`Store`] and, where the author may want it back, leaves a snapshot.

use serde_json::{Value, json};

use super::{Chapter, Outline};
use crate::domain::rename::{Finder, Renamer};
use crate::json::arr_ref;
use crate::store::{Doc, Res, Store, Tx, check_id, files, new_id};
use crate::{Error, Result, domain::structure};

fn not_found() -> Error {
    Error::NotFound("chapter not found".into())
}

/// The outline, read for an edit to `chapter_id` that must not overwrite a
/// change made since `base`.
async fn outline_for(tx: &Tx<'_>, chapter_id: &str, base: Option<&str>) -> Result<Outline> {
    check_id(chapter_id)?;
    tx.check(Res::Doc(Doc::Outline), base).await?;
    Ok(Outline::read(&tx.read(Doc::Outline).await))
}

/// Rewrite the picture placements: `f` gives each one's replacement, or
/// `None` to take it out. art.json is written only if something changed.
async fn replace_pictures(tx: &mut Tx<'_>, f: impl Fn(&Value) -> Option<Value>) -> Result<()> {
    let art = tx.read(Doc::Art).await;
    let before = arr_ref(&art, "placements");
    let after: Vec<Value> = before.iter().filter_map(&f).collect();
    if after.as_slice() != before {
        tx.write(Doc::Art, json!({ "placements": after })).await?;
    }
    Ok(())
}

/// Delete a chapter: out of the outline (unless the outline changed since
/// `base`), its prose file, and any art pinned to it, in one transaction.
/// Returns the stored outline, the new versions of what was written and the
/// snapshot.
pub async fn delete_chapter(store: &Store, id: &str, chapter_id: &str, base: Option<&str>) -> Result<(Value, Value, String)> {
    let mut tx = store.begin(id).await?;
    let mut outline = outline_for(&tx, chapter_id, base).await?;
    let title = outline.chapter(chapter_id).map(|c| c.title.clone()).unwrap_or_default();
    let snapshot = tx.remember(&format!("Delete “{title}”")).await;
    let before = outline.chapters.len();
    outline.chapters.retain(|c| c.id != chapter_id);
    if outline.chapters.len() == before {
        return Err(not_found());
    }
    let stored = tx.write(Doc::Outline, outline.to_value()).await?;
    replace_pictures(&mut tx, |p| (p["chapterId"] != chapter_id).then(|| p.clone())).await?;
    tx.remove_chapter(chapter_id).await?;
    let versions = Value::Object(std::mem::take(&mut tx.written));
    tx.commit().await?;
    Ok((stored, versions, snapshot))
}

/// Split a chapter at `at` (a UTF-16 offset into its saved prose): the
/// text after it becomes a new chapter right after, in the same act, with
/// any pictures placed there. Undoable. Returns the new chapter's id and
/// the snapshot.
pub async fn split_chapter(store: &Store, id: &str, chapter_id: &str, at: usize, base: Option<&str>) -> Result<(String, String)> {
    let mut tx = store.begin(id).await?;
    let mut outline = outline_for(&tx, chapter_id, base).await?;
    let pos = outline.chapters.iter().position(|c| c.id == chapter_id).ok_or_else(not_found)?;
    let text = store.read_chapter(id, chapter_id).await;
    let cut = structure::byte_index(&text, at);
    let (head, tail) = (text[..cut].trim_end(), text[cut..].trim_start());
    if head.is_empty() || tail.is_empty() {
        return Err(Error::BadRequest("Put the cursor inside the text, where the new chapter should start.".into()));
    }
    let this = &outline.chapters[pos];
    let snapshot = tx.remember(&format!("Split “{}”", this.title)).await;
    let new_id = new_id("ch");
    let next =
        Chapter { id: new_id.clone(), title: format!("{} (continued)", this.title), act_id: this.act_id.clone(), ..Chapter::default() };
    outline.chapters.insert(pos + 1, next);
    tx.write(Doc::Outline, outline.to_value()).await?;
    tx.write_chapter(chapter_id, head).await?;
    tx.write_chapter(&new_id, tail).await?;
    // Pictures anchored in the second half go with it.
    let moved = structure::paragraph_count(head) as f64;
    replace_pictures(&mut tx, |p| {
        let para = p["para"].as_f64().unwrap_or(0.0);
        let mut p = p.clone();
        if p["chapterId"] == chapter_id && para >= moved {
            p["chapterId"] = json!(new_id);
            p["para"] = json!(para - moved);
        }
        Some(p)
    })
    .await?;
    tx.commit().await?;
    Ok((new_id, snapshot))
}

/// Merge a chapter with the one after it: its prose, summary, beats and
/// pictures are added to this one's, and it is removed. Undoable.
/// Returns the snapshot.
pub async fn merge_next(store: &Store, id: &str, chapter_id: &str, base: Option<&str>) -> Result<String> {
    let mut tx = store.begin(id).await?;
    let mut outline = outline_for(&tx, chapter_id, base).await?;
    let pos = outline.chapters.iter().position(|c| c.id == chapter_id).ok_or_else(not_found)?;
    if pos + 1 >= outline.chapters.len() {
        return Err(Error::BadRequest("This is the last chapter; there's nothing after it to merge.".into()));
    }
    let next = outline.chapters.remove(pos + 1);
    let this = &mut outline.chapters[pos];
    let snapshot = tx.remember(&format!("Merge “{}” and “{}”", this.title, next.title)).await;
    this.summary = joined(&this.summary, &next.summary, " ");
    this.beats.extend(next.beats);
    let head = store.read_chapter(id, chapter_id).await;
    let tail = store.read_chapter(id, &next.id).await;
    let moved = structure::paragraph_count(&head) as f64;
    tx.write(Doc::Outline, outline.to_value()).await?;
    tx.write_chapter(chapter_id, &joined(head.trim_end(), tail.trim_start(), "\n\n")).await?;
    tx.remove_chapter(&next.id).await?;
    replace_pictures(&mut tx, |p| {
        let mut p = p.clone();
        if p["chapterId"] == next.id.as_str() {
            p["chapterId"] = json!(chapter_id);
            p["para"] = json!(p["para"].as_f64().unwrap_or(0.0) + moved);
        }
        Some(p)
    })
    .await?;
    tx.commit().await?;
    Ok(snapshot)
}

/// Two texts with `sep` between them, leaving out either when blank.
fn joined(a: &str, b: &str, sep: &str) -> String {
    [a, b].into_iter().filter(|x| !x.trim().is_empty()).collect::<Vec<_>>().join(sep)
}

/// Rename `from` to `to` everywhere: every chapter's prose, the outline,
/// the bible and the notes (see [`crate::domain::rename`]). Returns the chapters
/// that name it (id, title, count, a sample) and the count elsewhere;
/// with `apply`, also makes the change, undoably, and returns the
/// snapshot and new versions.
pub async fn rename(store: &Store, id: &str, from: &str, to: &str, apply: bool) -> Result<Value> {
    let r = Renamer::new(from, to);
    if r.is_empty() {
        return Err(Error::BadRequest("Give the new name.".into()));
    }
    let mut tx = store.begin(id).await?;
    // Read whole as JSON: a name may be in any field, known or not.
    let (outline, bible) = (tx.read(Doc::Outline).await, tx.read(Doc::Bible).await);
    let notes = tokio::fs::read_to_string(store.book_dir(id).join(files::NOTES)).await.unwrap_or_default();
    let mut named = Vec::new();
    for c in Outline::read(&outline).chapters {
        let text = store.read_chapter(id, &c.id).await;
        let n = r.count(&text);
        if n > 0 {
            named.push((c.id, c.title, n, r.sample(&text).unwrap_or_default(), text));
        }
    }
    let elsewhere = r.count_json(&outline) + r.count_json(&bible) + r.count(&notes);
    let chapters: Vec<Value> =
        named.iter().map(|(cid, title, n, sample, _)| json!({ "id": cid, "title": title, "count": n, "sample": sample })).collect();
    let total = named.iter().map(|c| c.2).sum::<usize>() + elsewhere;
    let mut out = json!({ "chapters": chapters, "elsewhere": elsewhere, "total": total });
    if !apply || total == 0 {
        return Ok(out);
    }
    out["snapshot"] = json!(tx.remember(&format!("Rename “{}” to “{}”", from.trim(), to.trim())).await);
    for (cid, _, _, _, text) in &named {
        tx.write_chapter(cid, &r.apply(text)).await?;
    }
    if r.count_json(&outline) > 0 {
        tx.write(Doc::Outline, r.apply_json(&outline)).await?;
    }
    if r.count_json(&bible) > 0 {
        tx.write(Doc::Bible, r.apply_json(&bible)).await?;
    }
    if r.count(&notes) > 0 {
        tx.write_notes(&r.apply(&notes)).await?;
    }
    out["versions"] = Value::Object(std::mem::take(&mut tx.written));
    tx.commit().await?;
    Ok(out)
}

/// Find (and with `apply`, replace) text in every chapter's prose, or
/// only in `only` when given. Undoable. Returns each chapter with matches,
/// its count and a few passages, and the snapshot when applied.
pub async fn replace_text(store: &Store, id: &str, finder: &Finder, only: Option<&[String]>, apply: bool, label: &str) -> Result<Value> {
    let mut tx = store.begin(id).await?;
    let outline = Outline::read(&tx.read(Doc::Outline).await);
    let mut found = Vec::new();
    for c in outline.chapters {
        if only.is_some_and(|o| !o.contains(&c.id)) {
            continue;
        }
        let text = store.read_chapter(id, &c.id).await;
        let n = finder.count(&text);
        if n > 0 {
            found.push((c.id, c.title, n, finder.samples(&text, 3), text));
        }
    }
    let total: usize = found.iter().map(|f| f.2).sum();
    let chapters: Vec<Value> =
        found.iter().map(|(cid, title, n, samples, _)| json!({ "id": cid, "title": title, "count": n, "samples": samples })).collect();
    let mut out = json!({ "chapters": chapters, "total": total });
    if !apply || total == 0 {
        return Ok(out);
    }
    out["snapshot"] = json!(tx.remember(label).await);
    for (cid, _, _, _, text) in &found {
        tx.write_chapter(cid, &finder.apply(text)).await?;
    }
    out["versions"] = Value::Object(std::mem::take(&mut tx.written));
    tx.commit().await?;
    Ok(out)
}
