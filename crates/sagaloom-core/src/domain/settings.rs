//! settings.json, typed. The defaults live here; the file keeps one level of
//! groups, so older settings read unchanged, and keys this build doesn't
//! know are kept.

use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use super::lenient;

/// A group as written, or its defaults if any field in it has the wrong
/// type: half a group read is worse than none (a temperature with no
/// window, say).
fn group<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).unwrap_or_default())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default, deserialize_with = "lenient::string")]
    pub default_model: String,
    /// For reading and checking (the bible, continuity, threads, summaries); blank for the writing model.
    #[serde(default, deserialize_with = "lenient::string")]
    pub helper_model: String,
    /// For drafting characters in a chat; blank for the writing model.
    #[serde(default, deserialize_with = "lenient::string")]
    pub character_model: String,
    #[serde(default, deserialize_with = "group")]
    pub generation: Generation,
    #[serde(default, deserialize_with = "group")]
    pub context: ContextSettings,
    #[serde(default, deserialize_with = "group")]
    pub appearance: Appearance,
    #[serde(default, deserialize_with = "group")]
    pub editor: EditorSettings,
    #[serde(default, deserialize_with = "group")]
    pub voice: VoiceSettings,
    #[serde(default, deserialize_with = "group")]
    pub image: ImageSettings,
    #[serde(default, deserialize_with = "group")]
    pub cloud: Cloud,
    #[serde(default, deserialize_with = "group")]
    pub connection: Connection,
    /// Words to aim for each day; 0 for none.
    #[serde(default, deserialize_with = "group")]
    pub goals: Goals,
    /// Zipped copies of changed books in `folder` (blank: off), the newest `keep` of each.
    #[serde(default, deserialize_with = "group")]
    pub backup: Backup,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_model: String::new(),
            helper_model: String::new(),
            character_model: String::new(),
            generation: Generation::default(),
            context: ContextSettings::default(),
            appearance: Appearance::default(),
            editor: EditorSettings::default(),
            voice: VoiceSettings::default(),
            image: ImageSettings::default(),
            cloud: Cloud::default(),
            connection: Connection::default(),
            goals: Goals::default(),
            backup: Backup::default(),
            rest: Map::new(),
        }
    }
}

impl Settings {
    /// Read from settings.json as merged with the defaults.
    pub fn from_value(v: &Value) -> Self {
        serde_json::from_value(v.clone()).unwrap_or_default()
    }

    /// The groups, by their key in settings.json.
    pub const GROUPS: &'static [&'static str] =
        &["generation", "context", "appearance", "editor", "voice", "image", "cloud", "connection", "backup", "goals"];
}

/// Ollama's sampling options, named as Ollama names them, so they're sent as
/// they are. `tuned` is Sagaloom's: prose from a known family uses that
/// family's own sampling.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct Generation {
    pub temperature: f64,
    pub top_p: f64,
    pub repeat_penalty: f64,
    pub num_ctx: u32,
    pub num_predict: u32,
    /// Prose from a known model family uses that family's own sampling.
    pub tuned: bool,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

impl Default for Generation {
    fn default() -> Self {
        Self { temperature: 0.8, top_p: 0.9, repeat_penalty: 1.1, num_ctx: 32768, num_predict: 700, tuned: true, rest: Map::new() }
    }
}

impl Generation {
    /// As sent to a provider.
    pub fn options(&self) -> Value {
        serde_json::to_value(self).unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default, rename_all = "camelCase")]
pub struct ContextSettings {
    /// The most words of the chapter before the cursor sent with a request; fewer when the model has less room.
    pub prose_words: u32,
    pub include_bible: bool,
    pub focus_bible: bool,
    pub include_summary: bool,
    pub auto_summary: bool,
    /// Continuity is checked when asked (it costs a model run per chapter); this checks on leaving one too.
    pub auto_continuity: bool,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

impl Default for ContextSettings {
    fn default() -> Self {
        Self {
            prose_words: 2000,
            include_bible: true,
            focus_bible: true,
            include_summary: true,
            auto_summary: true,
            auto_continuity: false,
            rest: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct Appearance {
    pub theme: String,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

impl Default for Appearance {
    fn default() -> Self {
        Self { theme: "frappe".into(), rest: Map::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default, rename_all = "camelCase")]
pub struct EditorSettings {
    pub font_size: f64,
    pub line_height: f64,
    pub measure: f64,
    pub spellcheck: bool,
    pub slant_dialogue: bool,
    pub tint_dialogue: bool,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_size: 18.0,
            line_height: 1.78,
            measure: 72.0,
            spellcheck: true,
            slant_dialogue: false,
            tint_dialogue: false,
            rest: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default, rename_all = "camelCase")]
pub struct VoiceSettings {
    #[serde(rename = "voiceURI")]
    pub voice_uri: String,
    pub rate: f64,
    pub lang: String,
    pub speak_questions: bool,
    pub fix_names: bool,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self { voice_uri: String::new(), rate: 1.0, lang: "en-US".into(), speak_questions: false, fix_names: true, rest: Map::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default, rename_all = "camelCase")]
pub struct ImageSettings {
    pub enabled: bool,
    pub backend: String,
    pub base_url: String,
    pub model: String,
    pub size: String,
    pub steps: u32,
    pub negative: String,
    pub workflow: String,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

impl Default for ImageSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            backend: "bundled".into(),
            base_url: String::new(),
            model: String::new(),
            size: "square".into(),
            steps: 0,
            negative: String::new(),
            workflow: String::new(),
            rest: Map::new(),
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default, rename_all = "camelCase")]
pub struct Cloud {
    pub enabled: bool,
    pub service: String,
    pub base_url: String,
    /// Never sent to the UI: it gets a mask when one is saved.
    pub api_key: String,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

/// By hand, so settings in a log line never show the key.
impl std::fmt::Debug for Cloud {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cloud")
            .field("enabled", &self.enabled)
            .field("service", &self.service)
            .field("base_url", &self.base_url)
            .field("api_key", &if self.api_key.is_empty() { "" } else { "(hidden)" })
            .finish_non_exhaustive()
    }
}

impl Default for Cloud {
    fn default() -> Self {
        Self { enabled: false, service: "openai".into(), base_url: String::new(), api_key: String::new(), rest: Map::new() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default, rename_all = "camelCase")]
pub struct Connection {
    /// Ollama's address, overriding the OLLAMA_HOST env var.
    pub ollama_host: String,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default, rename_all = "camelCase")]
pub struct Goals {
    pub daily_words: u32,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default, rename_all = "camelCase")]
pub struct Backup {
    pub folder: String,
    pub keep: u32,
    pub every_hours: u32,
    #[serde(flatten)]
    #[cfg_attr(test, ts(skip))]
    pub rest: Map<String, Value>,
}

impl Default for Backup {
    fn default() -> Self {
        Self { folder: String::new(), keep: 7, every_hours: 24, rest: Map::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn missing_settings_read_as_the_defaults() {
        let s = Settings::from_value(&json!({}));
        assert_eq!(s, Settings::default());
        assert_eq!(s.generation.num_ctx, 32768);
        assert_eq!(s.backup.keep, 7);
    }

    #[test]
    fn a_group_with_a_wrong_field_reads_as_its_defaults() {
        let s = Settings::from_value(&json!({ "generation": { "temperature": "hot", "num_ctx": 4096 }, "goals": { "dailyWords": 500 } }));
        assert_eq!(s.generation, Generation::default());
        assert_eq!(s.goals.daily_words, 500, "other groups are read as written");
    }

    #[test]
    fn unknown_keys_are_kept() {
        let v = json!({ "laterSetting": 1, "generation": { "min_p": 0.05 }, "editor": { "ruler": true } });
        let s = Settings::from_value(&v);
        let back = serde_json::to_value(&s).unwrap();
        assert_eq!(back["laterSetting"], 1);
        assert_eq!(back["generation"]["min_p"], 0.05);
        assert_eq!(back["editor"]["ruler"], true);
        assert_eq!(s.generation.options()["min_p"], 0.05, "an Ollama option set by hand is still sent");
    }

    #[test]
    fn integers_stay_integers_for_ollama() {
        assert_eq!(serde_json::to_string(&Generation::default().options()["num_ctx"]).unwrap(), "32768");
    }
}
