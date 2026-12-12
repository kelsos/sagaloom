//! Sampling that suits a model family, from its makers' own model cards.
//!
//! The author's sliders in Settings are one set of numbers for every model,
//! but families are trained for different ones: Gemma for a temperature of
//! 1.0 with top-k 64, Qwen (answering without thinking) for 0.7 with top-k 20
//! and a presence penalty. With tuning on (the default), prose from a known
//! family uses its own numbers; reading and checking keep their cool,
//! fixed temperatures whatever the model.

use serde_json::{Value, json};

/// A family's sampling for prose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    pub family: &'static str,
    pub temperature: f64,
    pub top_p: f64,
    pub top_k: u32,
    pub min_p: f64,
    pub repeat_penalty: f64,
    pub presence_penalty: f64,
}

/// Gemma 3 and 4: Google's recommended sampling. A small min-p trims the
/// unlikely tail that a temperature of 1.0 lets through on small models.
const GEMMA: Tuning =
    Tuning { family: "Gemma", temperature: 1.0, top_p: 0.95, top_k: 64, min_p: 0.05, repeat_penalty: 1.0, presence_penalty: 0.0 };

/// Qwen 3 and 3.5 answering without thinking: Qwen's recommended sampling.
/// Qwen warns against a repeat penalty; the presence penalty does that job.
const QWEN: Tuning =
    Tuning { family: "Qwen", temperature: 0.7, top_p: 0.8, top_k: 20, min_p: 0.0, repeat_penalty: 1.0, presence_penalty: 1.5 };

/// The model's name without its registry path or tag: `hf.co/x/gemma4:e4b` → `gemma4`.
fn base_name(model: &str) -> String {
    let name = model.rsplit('/').next().unwrap_or(model);
    name.split(':').next().unwrap_or(name).to_ascii_lowercase()
}

/// The tuning for a model, when its family is known.
pub fn for_model(model: &str) -> Option<Tuning> {
    let name = base_name(model);
    if name.starts_with("gemma3") || name.starts_with("gemma4") {
        Some(GEMMA)
    } else if name.starts_with("qwen3") {
        Some(QWEN)
    } else {
        None
    }
}

impl Tuning {
    /// As Ollama options.
    pub fn options(&self) -> Value {
        json!({
            "temperature": self.temperature,
            "top_p": self.top_p,
            "top_k": self.top_k,
            "min_p": self.min_p,
            "repeat_penalty": self.repeat_penalty,
            "presence_penalty": self.presence_penalty,
        })
    }
}

/// What a family needs on top of the caller's options for a reading (a
/// cool, structured answer about the text). Gemma 3 at 4B can fall into
/// repeating one sentence inside a string until the token limit, and
/// Ollama's repeat penalty looks back only 64 tokens, less than the
/// sentence. The same penalty over 256 tokens ended that loop in a
/// continuity check (5 of 5 finished, against 2 of 5). Not for long
/// inventive answers: on an outline the wider window made Gemma pile up
/// whitespace until Ollama aborted, in every live build. A stronger
/// penalty (1.15) is worse for reads too: the window reaches back into the
/// prompt, and the model, kept from quoting the chapter, answers with
/// nothing. Gemma's own prose sampling (temperature 1.0) loops as often.
pub fn reading(model: &str) -> Option<Value> {
    (for_model(model)? == GEMMA).then(|| json!({ "repeat_penalty": 1.1, "repeat_last_n": 256 }))
}

/// Put a known family's sampling into `options` (an Ollama options object),
/// in place of the author's general settings. Other options (the window,
/// the response length) are left as they are.
pub fn apply(options: &mut Value, model: &str) {
    let Some(t) = for_model(model) else { return };
    if let (Some(o), Value::Object(tuned)) = (options.as_object_mut(), t.options()) {
        o.extend(tuned);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_are_known_by_name_whatever_the_tag_or_registry() {
        assert_eq!(for_model("gemma4:e4b").map(|t| t.family), Some("Gemma"));
        assert_eq!(for_model("gemma3:4b-it-qat").map(|t| t.family), Some("Gemma"));
        assert_eq!(for_model("hf.co/unsloth/Qwen3.5-9B-GGUF:Q4_K_M").map(|t| t.family), Some("Qwen"));
        assert_eq!(for_model("qwen3.5:4b").map(|t| t.family), Some("Qwen"));
        assert_eq!(for_model("qwen2.5:7b"), None);
        assert_eq!(for_model("mistral-nemo:12b"), None);
    }

    #[test]
    fn gemma_reads_look_further_back_for_repeats() {
        assert_eq!(reading("gemma3:4b"), Some(json!({ "repeat_penalty": 1.1, "repeat_last_n": 256 })));
        assert_eq!(reading("hermes3:8b"), None, "other families keep Ollama's defaults");
        assert_eq!(reading("qwen3.5:4b"), None, "Qwen warns against a repeat penalty");
    }

    #[test]
    fn tuning_replaces_sampling_and_keeps_the_rest() {
        let mut o = json!({ "temperature": 0.8, "top_p": 0.9, "repeat_penalty": 1.1, "num_ctx": 8192, "num_predict": 700 });
        apply(&mut o, "gemma4:e4b");
        assert_eq!(o["temperature"], 1.0);
        assert_eq!(o["top_k"], 64);
        assert_eq!(o["repeat_penalty"], 1.0);
        assert_eq!(o["num_ctx"], 8192);
        assert_eq!(o["num_predict"], 700);

        let mut untouched = json!({ "temperature": 0.8 });
        apply(&mut untouched, "llama3.2:3b");
        assert_eq!(untouched, json!({ "temperature": 0.8 }));
    }
}
