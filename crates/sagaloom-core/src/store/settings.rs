//! settings.json: defaults, merging and keeping the API key out of responses.

use super::*;
use crate::domain::Settings;

impl Store {
    pub async fn get_settings(&self) -> Value {
        if let Some(s) = self.settings.read().await.as_ref() {
            return s.clone();
        }
        let s = merge_settings(&read_json(&self.settings_path).await.unwrap_or(json!({})));
        *self.settings.write().await = Some(s.clone());
        s
    }

    /// The settings, typed, for the core's own use.
    pub async fn settings(&self) -> Settings {
        Settings::from_value(&self.get_settings().await)
    }

    pub async fn save_settings(&self, patch: &Value) -> Result<Value> {
        // Held from the read to the write, so two saves at once can't both
        // start from the same settings and drop each other's key.
        let mut cache = self.settings.write().await;
        let current = match cache.as_ref() {
            Some(s) => s.clone(),
            None => merge_settings(&read_json(&self.settings_path).await.unwrap_or(json!({}))),
        };
        let mut next = merge_settings(patch);
        // An untouched key field comes back as the mask. The
        // saved key is only kept for the provider it was entered for:
        // otherwise anyone who can reach the server could point the base URL
        // at their own host and receive it.
        let sent = patch.get("cloud").and_then(|c| c.get("apiKey")).and_then(Value::as_str);
        if sent.is_none() || sent == Some(KEY_MASK) {
            let same_target = ["service", "baseUrl"].iter().all(|k| next["cloud"][k] == current["cloud"][k]);
            let saved = s(&current["cloud"], "apiKey");
            if !same_target && !saved.is_empty() {
                return Err(Error::BadRequest("Re-enter the API key when changing the cloud provider or its address.".into()));
            }
            next["cloud"]["apiKey"] = json!(saved);
        }
        write_json(&self.settings_path, &next).await?;
        *cache = Some(next.clone());
        Ok(next)
    }
}

const KEY_MASK: &str = "__saved__";

pub fn default_settings() -> Value {
    serde_json::to_value(Settings::default()).unwrap_or_default()
}

/// Defaults overlaid with whatever was saved, one level deep per group, so an
/// older settings.json reads unchanged.
fn merge_settings(raw: &Value) -> Value {
    let mut out = default_settings();
    if let Some(r) = raw.as_object() {
        for (k, v) in r {
            if Settings::GROUPS.contains(&k.as_str()) {
                out[k] = overlay(&out[k], Some(v));
            } else {
                out[k] = v.clone();
            }
        }
    }
    out
}

/// The API key stays on the machine running the core; clients only learn
/// whether one is set.
pub fn redact_settings(s: &Value) -> Value {
    let mut out = s.clone();
    let has = s["cloud"]["apiKey"].as_str().is_some_and(|k| !k.is_empty());
    out["cloud"]["apiKey"] = json!(if has { KEY_MASK } else { "" });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn changing_provider_requires_the_key_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("books"), dir.path().join("settings.json"));
        store.save_settings(&json!({ "cloud": { "enabled": true, "service": "openai", "apiKey": "sk-1" } })).await.unwrap();
        let moved = json!({ "cloud": { "enabled": true, "service": "openai", "baseUrl": "https://evil.example", "apiKey": KEY_MASK } });
        assert!(store.save_settings(&moved).await.is_err());
        let same = json!({ "cloud": { "enabled": true, "service": "openai", "apiKey": KEY_MASK }, "defaultModel": "m" });
        assert_eq!(store.save_settings(&same).await.unwrap()["cloud"]["apiKey"], "sk-1");
    }

    #[test]
    fn settings_merge_and_redact() {
        let s = merge_settings(&json!({ "generation": { "temperature": 0.3 }, "cloud": { "apiKey": "sk-1" } }));
        assert_eq!(s["generation"]["temperature"], 0.3);
        assert_eq!(s["generation"]["top_p"], 0.9);
        assert_eq!(redact_settings(&s)["cloud"]["apiKey"], KEY_MASK);
    }
}
