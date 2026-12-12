//! Drafts of a chapter and snapshots of the whole book, for undo.

use super::*;

impl Store {
    pub(super) fn drafts_dir(&self, id: &str, chapter_id: &str) -> PathBuf {
        self.book_dir(id).join(files::DRAFTS).join(chapter_id)
    }

    /// A chapter's kept drafts, newest first: id, when, words and why, not the text.
    pub async fn drafts(&self, id: &str, chapter_id: &str) -> Result<Vec<Value>> {
        check_id(id)?;
        check_id(chapter_id)?;
        let mut out = Vec::new();
        let Ok(mut dir) = fs::read_dir(self.drafts_dir(id, chapter_id)).await else { return Ok(out) };
        while let Ok(Some(e)) = dir.next_entry().await {
            if let Some(d) = read_json(&e.path()).await {
                out.push(json!({ "id": d["id"], "at": d["at"], "words": d["words"], "label": d["label"] }));
            }
        }
        out.sort_by_key(|d| std::cmp::Reverse(s(d, "at")));
        Ok(out)
    }

    /// One kept draft, text and all.
    pub async fn draft(&self, id: &str, chapter_id: &str, draft_id: &str) -> Result<Value> {
        check_id(id)?;
        check_id(chapter_id)?;
        check_id(draft_id)?;
        read_json(&self.drafts_dir(id, chapter_id).join(format!("{draft_id}.json")))
            .await
            .ok_or_else(|| Error::NotFound("That draft is gone.".into()))
    }

    /// Keep the chapter's saved text as a draft now, with why ("Before an AI
    /// rewrite"). Nothing is kept if it's empty or the same as the last one.
    pub async fn keep_draft(&self, id: &str, chapter_id: &str, label: &str) -> Result<Option<Value>> {
        check_id(id)?;
        check_id(chapter_id)?;
        let _guard = self.lock(id).await;
        let text = self.read_chapter(id, chapter_id).await;
        if text.trim().is_empty() {
            return Ok(None);
        }
        self.write_draft(id, chapter_id, &text, label).await
    }

    /// Whether replacing `before` with `after` should keep `before` as a
    /// draft: when the last draft is over ten minutes old (or there is none),
    /// or when a lot changes at once.
    pub(super) async fn draft_due(&self, id: &str, chapter_id: &str, before: &str, after: &str) -> bool {
        if before.trim().is_empty() || before == after {
            return false;
        }
        let (b, a) = (structure::word_count(before), structure::word_count(after));
        if b.abs_diff(a) >= 200 || b.abs_diff(a) * 4 >= b.max(1) {
            return true;
        }
        let last = self.drafts(id, chapter_id).await.unwrap_or_default().into_iter().next();
        let at = last.and_then(|d| chrono::DateTime::parse_from_rfc3339(&s(&d, "at")).ok());
        at.is_none_or(|at| chrono::Utc::now().signed_duration_since(at) > chrono::Duration::minutes(10))
    }

    /// Write `text` as a draft of the chapter, keeping only the newest
    /// twenty. None if the newest draft already has this text.
    pub(super) async fn write_draft(&self, id: &str, chapter_id: &str, text: &str, label: &str) -> Result<Option<Value>> {
        if let Some(last) = self.drafts(id, chapter_id).await?.into_iter().next()
            && s(&self.draft(id, chapter_id, &s(&last, "id")).await?, "text") == text
        {
            return Ok(None);
        }
        let dir = self.drafts_dir(id, chapter_id);
        let now = chrono::Utc::now();
        // Ids sort by time, so the newest is last on disk too.
        let draft_id = format!("d-{}", now.format("%Y%m%d%H%M%S%3f"));
        let at = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let d = json!({ "id": draft_id, "at": at, "words": structure::word_count(text), "label": label, "text": text });
        write_json(&dir.join(format!("{draft_id}.json")), &d).await?;
        let mut kept = Vec::new();
        if let Ok(mut entries) = fs::read_dir(&dir).await {
            while let Ok(Some(e)) = entries.next_entry().await {
                kept.push(e.path());
            }
        }
        kept.sort();
        for old in kept.iter().rev().skip(DRAFTS_KEEP) {
            let _ = fs::remove_file(old).await;
        }
        Ok(Some(json!({ "id": draft_id, "at": at, "words": d["words"], "label": label })))
    }

    pub(super) fn history_dir(&self, id: &str) -> PathBuf {
        self.book_dir(id).join(files::HISTORY)
    }

    /// Write a snapshot with each file's version after the change, so a
    /// restore can tell what has been edited since; keep the newest few.
    pub(super) async fn save_snapshot(&self, id: &str, snap: Snapshot, written: &serde_json::Map<String, Value>) -> Result<()> {
        let mut after = serde_json::Map::new();
        for key in snap.before.keys() {
            let ver = match written.get(key) {
                Some(v) => v.clone(),
                None => json!(self.version_of_key(id, key).await),
            };
            after.insert(key.clone(), ver);
        }
        let record = json!({ "id": snap.id, "at": now_iso(), "label": snap.label, "before": snap.before, "after": after });
        let dir = self.history_dir(id);
        write_json(&dir.join(format!("{}.json", snap.id)), &record).await?;
        for old in self.snapshots(id).await.iter().skip(HISTORY_KEEP) {
            let _ = fs::remove_file(dir.join(format!("{}.json", s(old, "id")))).await;
        }
        Ok(())
    }

    pub(super) async fn version_of_key(&self, id: &str, key: &str) -> String {
        let Some(res) = Res::parse(key) else { return String::new() };
        version(&fs::read(self.res_path(id, res)).await.unwrap_or_default())
    }

    /// Every snapshot of a book, newest first.
    pub(super) async fn snapshots(&self, id: &str) -> Vec<Value> {
        let Ok(mut rd) = fs::read_dir(self.history_dir(id)).await else { return Vec::new() };
        let mut out = Vec::new();
        while let Ok(Some(e)) = rd.next_entry().await {
            if let Some(v) = read_json(&e.path()).await {
                out.push(v);
            }
        }
        out.sort_by_key(|v| std::cmp::Reverse(s(v, "at")));
        out
    }

    /// The book's snapshots, newest first: id, when, what, and how many
    /// chapters the outline had then.
    pub async fn history(&self, id: &str) -> Result<Vec<Value>> {
        self.meta(id).await?;
        Ok(self
            .snapshots(id)
            .await
            .iter()
            .map(|v| json!({ "id": v["id"], "at": v["at"], "label": v["label"], "chapters": arr_ref(&v["before"]["outline"], "chapters").len() }))
            .collect())
    }

    /// Snapshot the outline as it is, before a change made from the client
    /// (removing an act). Returns the snapshot's id.
    pub async fn snapshot(&self, id: &str, label: &str) -> Result<String> {
        let mut tx = self.begin(id).await?;
        let snap = tx.remember(label).await;
        tx.commit().await?;
        Ok(snap)
    }

    /// Put the book back as a snapshot found it, unless the outline changed
    /// since `base`. The outline always goes back; every other file the
    /// change touched goes back only if nothing has changed it since, so
    /// later writing is never lost. The restore is itself undoable. Returns
    /// the `versions` keys that were kept as they are, and the new snapshot.
    pub async fn restore(&self, id: &str, snap_id: &str, base: Option<&str>) -> Result<(Vec<String>, String)> {
        check_id(snap_id)?;
        let snap = read_json(&self.history_dir(id).join(format!("{snap_id}.json")))
            .await
            .ok_or_else(|| Error::NotFound("That snapshot is gone.".into()))?;
        let mut tx = self.begin(id).await?;
        tx.check(Res::Doc(Doc::Outline), base).await?;
        let undo = tx.remember(&format!("Before restoring: {}", s(&snap, "label"))).await;
        let mut kept = Vec::new();
        for (key, before) in snap["before"].as_object().cloned().unwrap_or_default() {
            let Some(res) = Res::parse(&key) else { continue };
            if !matches!(res, Res::Doc(Doc::Outline)) && self.version_of_key(id, &key).await != s(&snap["after"], &key) {
                kept.push(key);
                continue;
            }
            match res {
                Res::Doc(doc) => drop(tx.write(doc, before).await?),
                Res::Chapter(ch) if before.as_str().unwrap_or_default().is_empty() => tx.remove_chapter(ch).await?,
                Res::Chapter(ch) => tx.write_chapter(ch, before.as_str().unwrap_or_default()).await?,
                Res::Notes => tx.write_notes(before.as_str().unwrap_or_default()).await?,
            }
        }
        tx.commit().await?;
        Ok((kept, undo))
    }
}
