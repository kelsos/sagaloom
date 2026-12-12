//! Uploaded images and fonts, and their manifest.

use super::*;

impl Store {
    pub(super) fn manifest_path(&self, id: &str) -> PathBuf {
        self.assets_dir(id).join("index.json")
    }

    pub async fn list_assets(&self, id: &str) -> Result<Vec<Value>> {
        check_id(id)?;
        Ok(read_json(&self.manifest_path(id)).await.and_then(|v| v.as_array().cloned()).unwrap_or_default())
    }

    /// Path of an asset's bytes. The file name comes from the manifest, so only
    /// its last component is trusted.
    pub(super) fn asset_file(&self, id: &str, item: &Value) -> Option<PathBuf> {
        let name = Path::new(item["file"].as_str()?).file_name()?;
        Some(self.assets_dir(id).join(name))
    }

    /// The bytes of a manifest entry the caller already holds.
    pub async fn asset_bytes(&self, id: &str, item: &Value) -> Option<Vec<u8>> {
        fs::read(self.asset_file(id, item)?).await.ok()
    }

    pub async fn add_asset(&self, id: &str, a: NewAsset<'_>) -> Result<Value> {
        let tx = self.begin(id).await?;
        let ext = EXT_BY_MIME.iter().find(|(m, _)| *m == a.mime).map(|(_, e)| e.to_string()).unwrap_or_else(|| {
            Path::new(a.name)
                .extension()
                .map(|e| format!(".{}", clip(&e.to_string_lossy().replace(|c: char| !c.is_ascii_alphanumeric(), ""), 5)))
                .unwrap_or(".bin".into())
        });
        let font = a.kind == AssetKind::Font;
        let asset_id = new_id(if font { "font" } else { "img" });
        let file = format!("{asset_id}{ext}");
        write_atomic(&self.assets_dir(id).join(&file), a.bytes).await?;
        let name: String = a.name.chars().map(|c| if c.is_alphanumeric() || " _.,'()-".contains(c) { c } else { '_' }).take(120).collect();
        let item = json!({
            "id": asset_id, "file": file, "kind": if font { "font" } else { "image" },
            "name": or(&name, "untitled"),
            "mime": a.mime, "bytes": a.bytes.len(),
            "w": a.w.map(f64::round).unwrap_or(0.0), "h": a.h.map(f64::round).unwrap_or(0.0),
            "addedAt": now_iso(),
        });
        let mut items = self.list_assets(id).await?;
        items.push(item.clone());
        write_json(&self.manifest_path(id), &Value::Array(items)).await?;
        tx.commit().await?;
        Ok(item)
    }

    pub async fn get_asset(&self, id: &str, asset_id: &str) -> Result<Option<(Value, Vec<u8>)>> {
        let Some(item) = self.list_assets(id).await?.into_iter().find(|a| a["id"] == asset_id) else {
            return Ok(None);
        };
        Ok(self.asset_bytes(id, &item).await.map(|bytes| (item, bytes)))
    }

    pub async fn delete_asset(&self, id: &str, asset_id: &str) -> Result<bool> {
        let mut tx = self.begin(id).await?;
        let items = self.list_assets(id).await?;
        let Some(item) = items.iter().find(|a| a["id"] == asset_id) else { return Ok(false) };
        if let Some(path) = self.asset_file(id, item) {
            let _ = fs::remove_file(path).await;
        }
        let rest: Vec<Value> = items.iter().filter(|a| a["id"] != asset_id).cloned().collect();
        write_json(&self.manifest_path(id), &Value::Array(rest)).await?;
        // Its placements go too, or the pages would show empty frames.
        let art = tx.read(Doc::Art).await;
        let placements: Vec<Value> = arr_ref(&art, "placements").iter().filter(|p| p["assetId"] != asset_id).cloned().collect();
        tx.write(Doc::Art, json!({ "placements": placements })).await?;
        tx.commit().await?;
        Ok(true)
    }
}
