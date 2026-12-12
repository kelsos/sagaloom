//! What is kept beside a book: continuity checks, milestones, the writing log and kept model results.

use super::*;

impl Store {
    /// The last continuity check of each chapter, by chapter id:
    /// `{ version, issues, checked }`, `version` being the chapter text's.
    pub async fn continuity(&self, id: &str) -> Value {
        read_json(&self.book_dir(id).join(files::CONTINUITY)).await.filter(Value::is_object).unwrap_or_else(|| json!({}))
    }

    /// Keep a chapter's continuity check, replacing the last one.
    pub async fn record_continuity(&self, id: &str, chapter_id: &str, check: Value) -> Result<()> {
        check_id(id)?;
        let _guard = self.lock(id).await;
        // A check that finishes after the book was deleted mustn't bring its folder back.
        self.present(id).await?;
        let path = self.book_dir(id).join(files::CONTINUITY);
        let mut all = read_json(&path).await.filter(Value::is_object).unwrap_or_else(|| json!({}));
        all[chapter_id] = check;
        write_json(&path, &all).await?;
        Ok(())
    }

    /// The book's milestones, oldest first.
    pub async fn milestones(&self, id: &str) -> Result<Vec<Value>> {
        self.meta(id).await?;
        Ok(self.read_milestones(id).await)
    }

    async fn read_milestones(&self, id: &str) -> Vec<Value> {
        read_json(&self.book_dir(id).join(files::MILESTONES)).await.and_then(|v| v.as_array().cloned()).unwrap_or_default()
    }

    /// Mark the book as it is now under `name`: each chapter's id, title and
    /// words. Returns the milestone.
    pub async fn add_milestone(&self, id: &str, name: &str) -> Result<Value> {
        check_id(id)?;
        // Read under the lock too, or two added at once lose one.
        let _guard = self.lock(id).await;
        self.present(id).await?;
        let outline = self.read_doc(id, Doc::Outline).await;
        let mut all = self.read_milestones(id).await;
        let mut chapters = Vec::new();
        for c in arr_ref(&outline, "chapters") {
            let words = structure::word_count(&self.read_chapter(id, &s(c, "id")).await);
            chapters.push(json!({ "id": c["id"], "title": c["title"], "words": words }));
        }
        let total: u64 = chapters.iter().filter_map(|c| c["words"].as_u64()).sum();
        let now = chrono::Utc::now();
        let m = json!({
            "id": format!("m-{}", now.format("%Y%m%d%H%M%S%3f")), "name": name, "at": now_iso(),
            "words": total, "chapters": chapters,
        });
        all.push(m.clone());
        write_json(&self.book_dir(id).join(files::MILESTONES), &json!(all)).await?;
        Ok(m)
    }

    pub async fn remove_milestone(&self, id: &str, milestone: &str) -> Result<()> {
        check_id(id)?;
        let _guard = self.lock(id).await;
        self.present(id).await?;
        let mut all = self.read_milestones(id).await;
        all.retain(|m| m["id"] != milestone);
        write_json(&self.book_dir(id).join(files::MILESTONES), &json!(all)).await?;
        Ok(())
    }

    /// Words added each day, across every book: `{"2026-11-22": 812}`, by
    /// the local date. Beside the settings, as the author's own record.
    pub(super) fn log_path(&self) -> PathBuf {
        self.settings_path.with_file_name("writing-log.json")
    }

    pub(super) async fn log_words(&self, words: usize) -> Result<()> {
        let _held = self.log.lock().await;
        let path = self.log_path();
        let mut log = read_json(&path).await.unwrap_or(json!({}));
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        log[&today] = json!(log[&today].as_u64().unwrap_or(0) + words as u64);
        write_json(&path, &log).await?;
        Ok(())
    }

    /// The last `days` days of the log, oldest first, today included, and
    /// how many days in a row up to today (or yesterday) had any words.
    pub async fn writing_log(&self, days: i64) -> Value {
        let log = read_json(&self.log_path()).await.unwrap_or(json!({}));
        let today = chrono::Local::now().date_naive();
        let on = |d: chrono::NaiveDate| log[d.format("%Y-%m-%d").to_string()].as_u64().unwrap_or(0);
        let list: Vec<Value> = (0..days)
            .rev()
            .map(|back| {
                let d = today - chrono::Duration::days(back);
                json!({ "date": d.format("%Y-%m-%d").to_string(), "words": on(d) })
            })
            .collect();
        // A streak still counts this morning if yesterday had words.
        let mut day = if on(today) > 0 { today } else { today - chrono::Duration::days(1) };
        let mut streak = 0;
        while on(day) > 0 {
            streak += 1;
            day -= chrono::Duration::days(1);
        }
        json!({ "days": list, "today": on(today), "streak": streak })
    }

    /// Finished model results, kept by a key that hashes everything they
    /// were made from, in the book's own folder so they go where the book
    /// goes (another books folder, the trash).
    pub(super) fn results_dir(&self, id: &str) -> PathBuf {
        self.book_dir(id).join(files::RESULTS)
    }

    /// The result kept under `key`, if there is one.
    pub async fn result(&self, id: &str, key: &str) -> Option<Value> {
        if !valid_id(id) || !valid_id(key) {
            return None;
        }
        read_json(&self.results_dir(id).join(format!("{key}.json"))).await
    }

    /// Keep a result under `key`, and only the newest [`RESULTS_KEEP`].
    pub async fn keep_result(&self, id: &str, key: &str, result: &Value) -> Result<()> {
        check_id(id)?;
        check_id(key)?;
        let _guard = self.lock(id).await;
        // A result that comes back after the book was deleted mustn't bring its folder back.
        self.present(id).await?;
        let dir = self.results_dir(id);
        write_json(&dir.join(format!("{key}.json")), result).await?;
        let mut kept: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
        if let Ok(mut entries) = fs::read_dir(&dir).await {
            while let Ok(Some(e)) = entries.next_entry().await {
                if let Some(at) = e.metadata().await.ok().and_then(|m| m.modified().ok()) {
                    kept.push((at, e.path()));
                }
            }
        }
        kept.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        for (_, old) in kept.iter().skip(RESULTS_KEEP) {
            let _ = fs::remove_file(old).await;
        }
        Ok(())
    }
}
