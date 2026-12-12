//! Books as a whole: the library, creating one, reading it whole, and the trash.

use super::*;
use crate::domain::Meta;

impl Store {
    pub async fn list_books(&self) -> Result<Vec<Value>> {
        fs::create_dir_all(&self.books_dir).await?;
        let mut rd = fs::read_dir(&self.books_dir).await?;
        let mut names = Vec::new();
        while let Some(e) = rd.next_entry().await? {
            let name = e.file_name().to_string_lossy().to_string();
            if e.file_type().await?.is_dir() && valid_id(&name) {
                names.push(name);
            }
        }
        let rows = join_all(names.into_iter().map(|name| async move {
            let meta = read_json(&self.meta_path(&name)).await?;
            let outline = self.read_doc(&name, Doc::Outline).await;
            let chapters = arr_ref(&outline, "chapters");
            // How far along it is, without reading the text: a chapter file
            // with anything in it has been begun.
            let sizes = join_all(chapters.iter().map(|c| {
                let path = self.chapter_path(&name, c["id"].as_str().unwrap_or(""));
                async move { fs::metadata(path).await.map(|m| m.len()).unwrap_or(0) }
            }))
            .await;
            let begun = sizes.iter().filter(|&&n| n > 0).count();
            let done = chapters.iter().filter(|c| c["status"] == "done").count();
            Some(json!({
                "id": name,
                "title": meta.get("title"), "author": meta.get("author"),
                "genre": str_or(&meta, "genre", ""), "premise": str_or(&meta, "premise", ""),
                "tags": meta.get("tags").filter(|t| t.is_array()).cloned().unwrap_or(json!([])),
                "kind": str_or(&meta, "kind", "novel"),
                "updatedAt": meta.get("updatedAt"),
                "chapterCount": chapters.len(),
                "begunCount": begun, "doneCount": done,
            }))
        }))
        .await;
        let mut out: Vec<Value> = rows.into_iter().flatten().collect();
        out.sort_by(|a, b| b["updatedAt"].as_str().unwrap_or("").cmp(a["updatedAt"].as_str().unwrap_or("")));
        Ok(out)
    }

    pub async fn create_book(&self, input: &Value) -> Result<Value> {
        let id = new_id("book");
        let now = now_iso();
        let mut meta = json!({});
        for k in ["title", "author", "genre", "premise", "pov", "tense", "kind", "ageBand", "wordTarget", "language"] {
            if let Some(v) = input.get(k) {
                meta[k] = v.clone();
            }
        }
        format::apply_meta_defaults(&mut meta);
        meta["id"] = json!(id);
        meta["synopsis"] = json!("");
        meta["createdAt"] = json!(now);
        meta["updatedAt"] = json!(now);
        meta["formatVersion"] = json!(format::CURRENT);
        let dir = self.book_dir(&id);
        write_json(&self.meta_path(&id), &meta).await?;
        for doc in [Doc::Bible, Doc::Outline, Doc::Plan] {
            write_json(&self.path(&id, doc), &doc.fallback()).await?;
        }
        fs::write(dir.join(files::NOTES), "").await?;
        fs::create_dir_all(dir.join(files::CHAPTERS)).await?;
        // A picture book starts on the square illustrated design. A novel gets
        // no design.json until the author changes something, so older builds
        // see the book as they wrote it.
        let preset = Meta::read(&meta).kind().design_preset;
        if preset != "classic" {
            write_json(&self.path(&id, Doc::Design), &preset_design(preset)).await?;
        }
        Ok(meta)
    }

    /// The whole book. Versions are read before the contents: if a file
    /// changes in between, the author's next save of it reports a conflict
    /// that isn't one, rather than overwriting a change they never saw.
    pub async fn get_book(&self, id: &str) -> Result<Value> {
        let versions = self.versions(id).await?;
        let (meta, outline, bible, plan, notes, design, art, assets, continuity) = tokio::join!(
            self.meta(id),
            self.read_doc(id, Doc::Outline),
            self.read_doc(id, Doc::Bible),
            self.read_doc(id, Doc::Plan),
            fs::read_to_string(self.book_dir(id).join(files::NOTES)),
            self.get_doc(id, Doc::Design),
            self.get_doc(id, Doc::Art),
            self.list_assets(id),
            self.continuity(id),
        );
        let meta = meta?;
        let chapters = join_all(arr_ref(&outline, "chapters").iter().map(|c| async move {
            let mut c = c.clone();
            c["content"] = json!(self.read_chapter(id, &s(&c, "id")).await);
            c
        }))
        .await;
        Ok(json!({
            "meta": meta, "bible": bible, "plan": plan, "notes": notes.unwrap_or_default(),
            "design": design?, "art": art?, "assets": assets?,
            "outline": { "acts": outline["acts"], "chapters": chapters },
            "versions": versions, "continuity": continuity,
        }))
    }

    /// Deleted books wait here, beside the settings (the app's own folder,
    /// not a books folder the author may share), for
    /// [`TRASH_DAYS`] before they go for good.
    pub fn trash_dir(&self) -> PathBuf {
        self.settings_path.with_file_name("trash")
    }

    /// Move a book to the trash, as `<id>~<deleted at, ms>`. Returns that
    /// name, to bring it back by; None if there was no such book.
    pub async fn delete_book(&self, id: &str) -> Result<Option<String>> {
        check_id(id)?;
        let _g = self.lock(id).await;
        let from = self.book_dir(id);
        if !fs::try_exists(&from).await.unwrap_or(false) {
            return Ok(None);
        }
        let name = format!("{id}~{}", chrono::Utc::now().timestamp_millis());
        move_dir(&from, &self.trash_dir().join(&name)).await?;
        Ok(Some(name))
    }

    /// The books in the trash, newest first; those deleted more than
    /// [`TRASH_DAYS`] ago are emptied out first.
    pub async fn list_trash(&self) -> Result<Vec<Value>> {
        let dir = self.trash_dir();
        let Ok(mut rd) = fs::read_dir(&dir).await else { return Ok(Vec::new()) };
        let cutoff = chrono::Utc::now().timestamp_millis() - TRASH_DAYS * 24 * 3600 * 1000;
        let mut out = Vec::new();
        while let Some(e) = rd.next_entry().await? {
            let name = e.file_name().to_string_lossy().to_string();
            let Some((id, at)) = name.split_once('~').and_then(|(id, at)| Some((id.to_string(), at.parse::<i64>().ok()?))) else {
                continue;
            };
            if at < cutoff {
                fs::remove_dir_all(e.path()).await.ok();
                continue;
            }
            let meta = read_json(&e.path().join(files::META)).await.unwrap_or(json!({}));
            let outline = read_json(&e.path().join(Doc::Outline.file())).await.unwrap_or(json!({}));
            let deleted = chrono::DateTime::from_timestamp_millis(at).map(|d| d.to_rfc3339()).unwrap_or_default();
            out.push(json!({
                "trashId": name, "id": id, "title": s(&meta, "title"), "author": s(&meta, "author"),
                "chapterCount": arr_ref(&outline, "chapters").len(), "deletedAt": deleted,
            }));
        }
        out.sort_by_key(|b| std::cmp::Reverse(s(b, "deletedAt")));
        Ok(out)
    }

    /// Bring a book back from the trash, under its old id if that's free
    /// (else a new one). Returns its meta.
    pub async fn restore_trash(&self, trash_id: &str) -> Result<Value> {
        let from = self.trashed(trash_id).await?;
        let old = trash_id.split_once('~').map_or(trash_id, |(id, _)| id);
        // Asked under the id's lock, so two restores at once can't both find it free.
        let (id, _g) = {
            let g = self.lock(old).await;
            if fs::try_exists(self.book_dir(old)).await.unwrap_or(true) {
                drop(g);
                let id = new_id("book");
                let g = self.lock(&id).await;
                (id, g)
            } else {
                (old.to_string(), g)
            }
        };
        move_dir(&from, &self.book_dir(&id)).await?;
        let mut meta = read_json(&self.meta_path(&id)).await.unwrap_or(json!({}));
        if meta["id"] != json!(id) {
            meta["id"] = json!(id);
            write_json(&self.meta_path(&id), &meta).await?;
        }
        Ok(meta)
    }

    /// Delete a book in the trash for good.
    pub async fn purge_trash(&self, trash_id: &str) -> Result<()> {
        let dir = self.trashed(trash_id).await?;
        fs::remove_dir_all(dir).await?;
        Ok(())
    }

    pub(super) async fn trashed(&self, trash_id: &str) -> Result<PathBuf> {
        let ok = trash_id.split_once('~').is_some_and(|(id, at)| valid_id(id) && at.parse::<i64>().is_ok());
        let dir = self.trash_dir().join(trash_id);
        if !ok || !fs::metadata(&dir).await.is_ok_and(|m| m.is_dir()) {
            return Err(Error::NotFound("That book isn't in the trash.".into()));
        }
        Ok(dir)
    }
}
