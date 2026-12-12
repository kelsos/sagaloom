//! Where model calls go. Models run in Ollama unless their id starts with
//! `cloud:`, which sends them to the OpenAI-compatible or Anthropic service
//! set up in settings. A cloud stream is rewritten line by line as Ollama's
//! NDJSON, so the UI reads one format whichever runs the model.

use crate::domain::Settings;
use crate::model::message::{Message, Role};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use bytes::Bytes;
use futures::stream::{BoxStream, StreamExt};
use serde_json::{Value, json};

use crate::json::{arr_ref, clip, or, s};
use crate::model::lines::LineBuffer;
use crate::model::schemas::Schema;
use crate::{Error, Result};

const CLOUD_PREFIX: &str = "cloud:";

fn is_cloud_model(m: &str) -> bool {
    m.starts_with(CLOUD_PREFIX)
}

fn bare_model(m: &str) -> &str {
    m.strip_prefix(CLOUD_PREFIX).unwrap_or(m)
}

/// Accept a bare host, host:port or full URL and turn it into something we can
/// connect to. `0.0.0.0` is a bind address, and `localhost` may resolve to ::1
/// while Ollama listens on 127.0.0.1, so both become 127.0.0.1.
fn resolve_ollama_host(raw: &str) -> String {
    let fallback = "http://127.0.0.1:11434".to_string();
    let mut h = raw.trim().trim_end_matches('/').to_string();
    if h.is_empty() {
        return fallback;
    }
    if !h.to_ascii_lowercase().starts_with("http://") && !h.to_ascii_lowercase().starts_with("https://") {
        h = format!("http://{h}");
    }
    let (scheme, rest) = h.split_once("://").unwrap();
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() {
        return fallback;
    }
    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        match stripped.split_once(']') {
            Some((h6, p)) => (format!("[{h6}]"), p.strip_prefix(':').unwrap_or("").to_string()),
            None => return fallback,
        }
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => (h.to_string(), p.to_string()),
            _ => (authority.to_string(), String::new()),
        }
    };
    let host = match host.as_str() {
        "0.0.0.0" | "::" | "[::]" | "localhost" => "127.0.0.1".to_string(),
        _ => host,
    };
    let port = if port.is_empty() { "11434".into() } else { port };
    format!("{}://{host}:{port}", scheme.to_ascii_lowercase())
}

type ByteStream = BoxStream<'static, Result<Bytes>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CloudService {
    OpenAi,
    Anthropic,
}

struct CloudDef {
    id: &'static str,
    service: CloudService,
    label: &'static str,
    default_base: &'static str,
    hint: &'static str,
}

const CLOUD: [CloudDef; 2] = [
    CloudDef {
        id: "openai",
        service: CloudService::OpenAi,
        label: "OpenAI-compatible",
        default_base: "https://api.openai.com/v1",
        hint: "Works with OpenRouter, Groq, Together and other OpenAI-compatible servers.",
    },
    CloudDef {
        id: "anthropic",
        service: CloudService::Anthropic,
        label: "Anthropic",
        default_base: "https://api.anthropic.com/v1",
        hint: "Claude models, direct.",
    },
];

#[derive(Clone)]
pub enum Provider {
    Ollama { base: String },
    Cloud { service: CloudService, base: String, key: String },
}

/// By hand, so a provider in a log line never shows its key.
impl std::fmt::Debug for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Provider::Ollama { base } => f.debug_struct("Ollama").field("base", base).finish(),
            Provider::Cloud { service, base, key } => f
                .debug_struct("Cloud")
                .field("service", service)
                .field("base", base)
                .field("key", &if key.is_empty() { "" } else { "(hidden)" })
                .finish(),
        }
    }
}

pub fn cloud_services() -> Value {
    Value::Array(CLOUD.iter().map(|c| json!({ "id": c.id, "label": c.label, "defaultBaseUrl": c.default_base, "hint": c.hint })).collect())
}

/// Ollama's address: settings first, then the environment, then the default.
pub fn ollama_base(settings: &Settings, env: Option<&str>) -> String {
    resolve_ollama_host(or(settings.connection.ollama_host.trim(), env.unwrap_or("")))
}

pub fn cloud_provider(settings: &Settings) -> Option<Provider> {
    let c = &settings.cloud;
    if !c.enabled || c.api_key.is_empty() {
        return None;
    }
    let def = CLOUD.iter().find(|d| d.id == c.service)?;
    let base = or(c.base_url.trim(), def.default_base).trim_end_matches('/').to_string();
    Some(Provider::Cloud { service: def.service, base, key: c.api_key.clone() })
}

/// The provider a model runs on. Models are local by default; only a cloud
/// model's id sends a request off the machine.
pub fn provider_for(model: &str, settings: &Settings, env: Option<&str>) -> Result<Provider> {
    if model.trim().is_empty() {
        return Err(Error::BadRequest("Couldn't start: no model is chosen. Choose one in the top bar.".into()));
    }
    if is_cloud_model(model) {
        return cloud_provider(settings).ok_or_else(|| {
            Error::BadRequest("Couldn't use that model: it runs on a cloud service, and none is set up. Add one in Settings.".into())
        });
    }
    Ok(Provider::Ollama { base: ollama_base(settings, env) })
}

fn split_system(messages: &[Message]) -> (Option<String>, Vec<Message>) {
    let sys: Vec<String> = messages.iter().filter(|m| m.role == Role::System).map(|m| m.content.clone()).collect();
    let rest = messages.iter().filter(|m| m.role != Role::System).cloned().collect();
    (if sys.is_empty() { None } else { Some(sys.join("\n\n")) }, rest)
}

pub(crate) fn ndjson(v: Value) -> Bytes {
    let mut out = serde_json::to_vec(&v).unwrap();
    out.push(b'\n');
    Bytes::from(out)
}

fn text_line(content: &str, done: bool) -> Bytes {
    ndjson(json!({ "message": { "role": "assistant", "content": content }, "done": done }))
}

/// The last line of a stream that failed, carrying the same error code a
/// non-streaming response would.
pub fn error_line(e: &Error) -> Bytes {
    ndjson(json!({ "error": e.to_string(), "code": e.code(), "done": true }))
}

/// The provider's own error message from a JSON error body, if it has one.
fn error_detail(v: &Value) -> Option<String> {
    let e = v.get("error")?;
    e.get("message").and_then(Value::as_str).or(e.as_str()).map(String::from)
}

/// Turn an SSE byte stream into Ollama-shaped NDJSON using `extract` to pull
/// the text delta out of each event. An error event ends the stream with an
/// error line instead of passing for an empty success.
fn ndjson_from_sse(resp: reqwest::Response, extract: fn(&Value) -> Option<&str>) -> ByteStream {
    let mut upstream = resp.bytes_stream();
    let s = async_stream::stream! {
        let mut lines = LineBuffer::default();
        while let Some(chunk) = upstream.next().await {
            let chunk = match chunk { Ok(c) => c, Err(e) => { yield Err(e.into()); return; } };
            for line in lines.push(&chunk) {
                let Some(payload) = line.strip_prefix("data:").map(str::trim) else { continue };
                if payload.is_empty() || payload == "[DONE]" { continue; }
                let Ok(v) = serde_json::from_str::<Value>(payload) else { continue };
                if let Some(err) = error_detail(&v) {
                    yield Ok(error_line(&Error::Upstream(err)));
                    return;
                }
                if let Some(text) = extract(&v).filter(|t| !t.is_empty()) {
                    yield Ok(text_line(text, false));
                }
            }
        }
        yield Ok(text_line("", true));
    };
    s.boxed()
}

pub struct ChatRequest<'a> {
    pub model: &'a str,
    pub messages: &'a [Message],
    /// Constrain the answer to this JSON schema (planning calls). None for prose.
    pub schema: Option<&'a Schema>,
    /// Ollama-style generation options (temperature, top_p, num_predict…).
    pub options: &'a Value,
}

// ------------------------------------------------------------ context ----
//
// Ollama gives a model `num_ctx` tokens of room and, when a prompt is longer,
// quietly drops its start: the system prompt and the bible go first, and the
// model just gets worse. So every request is measured and given a window
// that fits it, within the model's own limit and the author's ceiling (the
// `num_ctx` setting), or refused with a reason. Changing the window makes
// Ollama reload the model, so windows only grow, in powers of two.

/// Roughly how many tokens some text takes. English prose runs near four
/// characters a token; counting three and a half errs on the side of room.
pub fn tokens(text: &str) -> u64 {
    (text.chars().count() as u64 * 2).div_ceil(7)
}

/// Roughly how many tokens a request's messages (and schema) take.
pub fn prompt_tokens(messages: &[Message], schema: Option<&Schema>) -> u64 {
    messages.iter().map(|m| tokens(&m.content) + 4).sum::<u64>() + schema.map_or(0, |sc| tokens(&sc.schema.to_string()))
}

/// Room kept for the answer: its set length, or this when none is set.
pub fn answer_room(options: &Value) -> u64 {
    crate::json::num(options, "num_predict").filter(|n| *n > 0.0).map_or(2048, |n| n as u64) + SLACK
}

/// How long Ollama keeps a model loaded after a request.
const KEEP_LOADED: &str = "30m";

/// Tokens of slack for the chat template and the estimate's misses.
const SLACK: u64 = 256;
/// The smallest window given.
const SMALLEST: u64 = 4096;

/// What `/api/show` says of a local model: its own context length, and
/// whether it thinks before answering (qwen3, deepseek-r1…).
#[derive(Clone, Copy, Default)]
struct Info {
    max: Option<u64>,
    thinks: bool,
}

/// What's known of a model at an address: its info, once asked, the
/// window it was last given, and how far [`tokens`] undercounts its
/// tokenizer.
#[derive(Default)]
struct Known {
    info: Option<Info>,
    window: u64,
    /// Tokens Ollama counted for a prompt over those [`prompt_tokens`]
    /// estimated, at the most seen; 0 until an answer says.
    ratio: f64,
}

/// The range a model's ratio is kept in: outside it, a count is more
/// likely a mistake than a tokenizer. Gemma 3 counts about 0.7 of the
/// estimate.
const RATIO_RANGE: (f64, f64) = (0.6, 2.0);

/// The ratio after an answer whose prompt Ollama counted at `counted`
/// tokens where `estimated` were reckoned: the most seen. Current Ollama
/// counts the whole prompt even when it had it cached; older versions
/// count only what they read, which is low, and taking the most keeps
/// such a count from lowering a real one.
fn raised(ratio: f64, counted: u64, estimated: u64) -> f64 {
    if counted == 0 || estimated == 0 {
        return ratio;
    }
    let seen = (counted as f64 / estimated as f64).clamp(RATIO_RANGE.0, RATIO_RANGE.1);
    if ratio == 0.0 { seen } else { ratio.max(seen) }
}

/// `prompt_eval_count` from an Ollama answer, or a streamed chunk holding
/// its last line.
fn counted(chunk: &[u8]) -> Option<u64> {
    let text = std::str::from_utf8(chunk).ok()?;
    let at = text.rfind("\"prompt_eval_count\":")? + "\"prompt_eval_count\":".len();
    text[at..].trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

static KNOWN: LazyLock<Mutex<HashMap<String, Known>>> = LazyLock::new(Default::default);

/// The window for a request that needs `need` tokens, given the last window
/// and the limit: the next power of two, never smaller than before.
fn window(need: u64, last: u64, limit: Option<u64>) -> u64 {
    let want = need.next_power_of_two().max(SMALLEST).max(last);
    limit.map_or(want, |l| want.min(l))
}

/// An answer without a `<think>…</think>` block a model wrote into it anyway
/// (older Ollama, or a server that doesn't separate the reasoning).
fn without_thinking(text: &str) -> String {
    match (text.find("<think>"), text.find("</think>")) {
        (Some(a), Some(b)) if a < b => format!("{}{}", &text[..a], &text[b + "</think>".len()..]).trim().to_string(),
        // Cut off mid-thought, or only the end tag (the start was in the template).
        (None, Some(b)) => text[b + "</think>".len()..].trim().to_string(),
        _ => text.to_string(),
    }
}

/// The options Ollama is sent. Prose (`tuned` set, as the author's general
/// settings have it by default) takes its family's own sampling; a
/// structured answer keeps the caller's. The flag itself isn't Ollama's, so
/// it's never sent.
fn ollama_options(options: &Value, model: &str, output: Output<'_>) -> Value {
    let mut o = options.clone();
    let tuned = o.as_object_mut().and_then(|m| m.remove("tuned")).is_some_and(|v| v == json!(true));
    if tuned && matches!(output, Output::Text) {
        crate::model::tuning::apply(&mut o, model);
    }
    o
}

/// Where a model closed a JSON string with a typographic quote. Under the
/// grammar that quote is only more text, so the string stays open, and a
/// small model that believes its answer is finished writes on to the token
/// limit ("…the key’s purpose.”} 223 words. 103 characters. 103…"). Prose
/// doesn't put a closing bracket after a closing quote, so a structured
/// answer is cut at the quote and [`closed`] finishes it as the model
/// meant. Gemma pads the gap with any whitespace, no-break spaces too.
/// Gemma sometimes writes its image token where a paragraph break belongs.
const IMAGE_TOKEN: &str = "<start_of_image>";

/// Text from the model with Gemma's image token turned back into the
/// paragraph break it stands for. `escaped` is for text inside a JSON string.
fn without_image_token(text: &str, escaped: bool) -> String {
    if !text.contains(IMAGE_TOKEN) {
        return text.to_string();
    }
    text.replace(&format!(" {IMAGE_TOKEN}"), IMAGE_TOKEN).replace(IMAGE_TOKEN, if escaped { "\\n\\n" } else { "\n\n" })
}

fn spill_at(text: &str) -> Option<usize> {
    text.match_indices('\u{201d}').map(|(i, _)| i).find(|&i| text[i + 3..].trim_start().starts_with(['}', ']']))
}

/// A string from a structured answer cut where the model tried to end it
/// with a curly quote and wrote on: a closing quote that closes no opening
/// one, followed by an opening quote, a bracket or a comma. Gemma does it
/// inside a string as well as at its end, so a spill can leave a second,
/// made-up string in the first. A closing quote that ends dialogue is paired
/// and stays.
fn unspilled_string(text: &str) -> &str {
    let mut open = 0usize;
    for (i, c) in text.char_indices() {
        match c {
            '\u{201c}' => open += 1,
            '\u{201d}' if open > 0 => open -= 1,
            '\u{201d}' => {
                let rest = text[i + c.len_utf8()..].trim_start();
                if rest.starts_with(['\u{201c}', '}', ']', ',']) {
                    return text[..i].trim_end();
                }
            }
            _ => {}
        }
    }
    text
}

/// Every string in a structured answer [unspilled](unspilled_string).
fn unspill(v: &mut Value) {
    match v {
        Value::String(s) => {
            let cut = unspilled_string(s);
            if cut.len() < s.len() {
                *s = cut.to_string();
            }
        }
        Value::Array(a) => a.iter_mut().for_each(unspill),
        Value::Object(o) => o.values_mut().for_each(unspill),
        _ => {}
    }
}

/// Ollama's answer when it gives up on a model that writes one token over
/// and over. It comes early and by chance, so it's worth one more try.
const REPEAT_ABORT: &str = "token repeat limit reached";

/// JSON stopped inside a string, finished: the string closed, then the
/// open brackets. None when that still doesn't parse.
fn closed(text: &str) -> Option<String> {
    let (mut open, mut in_string, mut escaped) = (Vec::new(), false, false);
    for c in text.chars() {
        match (in_string, c) {
            (true, _) if escaped => escaped = false,
            (true, '\\') => escaped = true,
            (true, '"') | (false, '"') => in_string = !in_string,
            (false, '{') => open.push('}'),
            (false, '[') => open.push(']'),
            (false, '}' | ']') => {
                open.pop();
            }
            _ => {}
        }
    }
    let mut out = text.trim_end().to_string();
    if in_string {
        out.push('"');
    }
    out.extend(open.iter().rev());
    serde_json::from_str::<Value>(&out).ok().map(|_| out)
}

/// What shape the answer must take.
#[derive(Clone, Copy)]
enum Output<'a> {
    Text,
    /// Constrained to a schema, by whatever means the provider offers.
    Schema(&'a Schema),
    /// Any JSON object: the fallback for OpenAI-compatible servers that
    /// don't support `json_schema`.
    AnyJson,
}

/// The single tool Anthropic is made to call when an answer must follow a
/// schema; its input is the answer.
const ANSWER_TOOL: &str = "answer";

/// Set `body[key]` only when there's a value.
fn set_opt<T: serde::Serialize>(body: &mut Value, key: &str, v: Option<T>) {
    if let Some(v) = v {
        body[key] = json!(v);
    }
}

impl Provider {
    fn is_cloud(&self) -> bool {
        matches!(self, Provider::Cloud { .. })
    }

    fn label(&self) -> &'static str {
        match self {
            Provider::Ollama { .. } => "Ollama",
            Provider::Cloud { service: CloudService::OpenAi, .. } => "Provider",
            Provider::Cloud { service: CloudService::Anthropic, .. } => "Anthropic",
        }
    }

    fn base(&self) -> &str {
        match self {
            Provider::Ollama { base } | Provider::Cloud { base, .. } => base,
        }
    }

    fn auth(&self, rb: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match self {
            Provider::Ollama { .. } => rb,
            Provider::Cloud { service: CloudService::OpenAi, key, .. } => rb.bearer_auth(key),
            Provider::Cloud { service: CloudService::Anthropic, key, .. } => {
                rb.header("x-api-key", key).header("anthropic-version", "2023-06-01")
            }
        }
    }

    fn unreachable(&self, e: reqwest::Error) -> Error {
        if !e.is_connect() && !e.is_timeout() {
            return e.into();
        }
        Error::Unreachable(match self {
            Provider::Ollama { base } => format!("Ollama isn't responding at {base}. Start it, or check its address in Settings."),
            Provider::Cloud { base, .. } => format!("Can't reach the cloud provider at {base}."),
        })
    }

    /// Send a request, turning a non-2xx answer into a typed error with the
    /// provider's own message.
    async fn send(&self, rb: reqwest::RequestBuilder, what: &str) -> Result<reqwest::Response> {
        let r = self.auth(rb).send().await.map_err(|e| self.unreachable(e))?;
        if r.status().is_success() {
            return Ok(r);
        }
        let status = r.status().as_u16();
        let body = r.text().await.unwrap_or_default();
        let detail = serde_json::from_str::<Value>(&body).ok().as_ref().and_then(error_detail).unwrap_or_else(|| clip(&body, 300));
        // Ollama: 404 {"error":"model \"x\" not found, try pulling it first"}
        if let Some(model) = detail.split('"').nth(1).filter(|_| status == 404 && detail.contains("not found")) {
            return Err(Error::ModelMissing(model.to_string()));
        }
        Err(Error::Upstream(format!("{} {what} {status}: {detail}", self.label())))
    }

    fn known_key(&self, model: &str) -> String {
        format!("{} {}", self.base(), bare_model(model))
    }

    /// What a local model's `/api/show` says, asked once.
    async fn model_info(&self, http: &reqwest::Client, model: &str) -> Option<Info> {
        let key = self.known_key(model);
        if let Some(info) = KNOWN.lock().unwrap().get(&key).and_then(|k| k.info) {
            return Some(info);
        }
        let ask = http.post(format!("{}/api/show", self.base())).json(&json!({ "model": bare_model(model) }));
        // Not answering isn't an answer: ask again next time.
        let shown: Value = self.send(ask.timeout(Duration::from_secs(8)), "/api/show").await.ok()?.json().await.ok()?;
        let info = Info {
            max: shown["model_info"]
                .as_object()
                .and_then(|o| o.iter().find(|(k, _)| k.ends_with(".context_length")).and_then(|(_, v)| v.as_u64())),
            thinks: arr_ref(&shown, "capabilities").iter().any(|c| c == "thinking"),
        };
        KNOWN.lock().unwrap().entry(key).or_default().info = Some(info);
        Some(info)
    }

    /// The most context a request can have: the model's own limit and the
    /// author's ceiling (`num_ctx`), when known. None for the cloud, whose
    /// models take far more than a book's prompts.
    pub async fn limit(&self, http: &reqwest::Client, model: &str, options: &Value) -> Option<u64> {
        if self.is_cloud() {
            return None;
        }
        let ceiling = crate::json::num(options, "num_ctx").filter(|n| *n > 0.0).map(|n| n as u64);
        match (ceiling, self.model_info(http, model).await.and_then(|i| i.max)) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// The options for a request, with a window that fits it, and whether
    /// the model thinks first; or a reason it can't fit.
    async fn fit(&self, http: &reqwest::Client, req: &ChatRequest<'_>) -> Result<(Value, bool)> {
        let mut options = req.options.clone();
        if self.is_cloud() {
            return Ok((options, false));
        }
        let need = (prompt_tokens(req.messages, req.schema) as f64 * self.ratio(req.model)).ceil() as u64 + answer_room(req.options);
        let limit = self.limit(http, req.model, req.options).await;
        if let Some(limit) = limit.filter(|l| need > *l) {
            return Err(Error::TooLong(format!(
                "This needs about {need} tokens of context and {} takes {limit} here. Choose a model with a larger context, raise the largest context window in Settings, or send less.",
                bare_model(req.model)
            )));
        }
        let mut known = KNOWN.lock().unwrap();
        let k = known.entry(self.known_key(req.model)).or_default();
        k.window = window(need, k.window, limit);
        options["num_ctx"] = json!(k.window);
        Ok((options, k.info.is_some_and(|i| i.thinks)))
    }

    /// How many tokens this model really takes for each one [`prompt_tokens`]
    /// estimates, as its answers have shown (less than 1 for a tokenizer
    /// that packs more into a token): 1 for a model not yet heard from,
    /// and for the cloud.
    pub fn ratio(&self, model: &str) -> f64 {
        if self.is_cloud() {
            return 1.0;
        }
        KNOWN.lock().unwrap().get(&self.known_key(model)).map_or(1.0, |k| if k.ratio == 0.0 { 1.0 } else { k.ratio })
    }

    /// Learn from an answer how many tokens the prompt took.
    fn heard(&self, model: &str, counted: u64, estimated: u64) {
        let mut known = KNOWN.lock().unwrap();
        let k = known.entry(self.known_key(model)).or_default();
        k.ratio = raised(k.ratio, counted, estimated);
        tracing::debug!(model, counted, estimated, ratio = k.ratio, "prompt tokens");
    }

    pub async fn list_models(&self, http: &reqwest::Client) -> Result<Vec<Value>> {
        let (path, list_key) = match self {
            Provider::Ollama { .. } => ("/api/tags", "models"),
            Provider::Cloud { .. } => ("/models", "data"),
        };
        let r = self.send(http.get(format!("{}{path}", self.base())).timeout(Duration::from_secs(8)), path).await?;
        let data: Value = r.json().await?;
        Ok(arr_ref(&data, list_key)
            .iter()
            .map(|m| match self {
                Provider::Ollama { .. } => json!({
                    "name": m["name"], "size": m["size"],
                    "family": m["details"]["family"], "parameterSize": m["details"]["parameter_size"],
                    "where": "local",
                    "tuning": crate::model::tuning::for_model(&s(m, "name")).map(|t| {
                        let mut o = t.options();
                        o["family"] = json!(t.family);
                        o
                    }),
                }),
                Provider::Cloud { .. } => json!({ "name": format!("{CLOUD_PREFIX}{}", s(m, "id")), "where": "cloud" }),
            })
            .collect())
    }

    /// Build the chat request for this provider. Ollama gets every sampling
    /// option as set; a cloud API gets temperature, top_p and the answer
    /// length, as it has nothing that means the same as Ollama's repeat
    /// penalty or context size.
    fn chat_request(
        &self,
        http: &reqwest::Client,
        req: &ChatRequest<'_>,
        stream: bool,
        output: Output<'_>,
        thinks: bool,
    ) -> (reqwest::RequestBuilder, &'static str) {
        let opt = |k: &str| crate::json::num(req.options, k);
        let max_tokens = opt("num_predict").map(|n| n.round().max(1.0) as u64);
        let mut body = json!({ "model": bare_model(req.model), "messages": req.messages, "stream": stream });
        let path = match self {
            Provider::Ollama { .. } => {
                // Ollama turns a schema in `format` into a grammar the model must follow.
                match output {
                    Output::Schema(s) => body["format"] = s.schema.clone(),
                    Output::AnyJson => body["format"] = json!("json"),
                    Output::Text => {}
                }
                body["options"] = ollama_options(req.options, req.model, output);
                // Ollama unloads a model after five idle minutes; an author
                // pausing to think shouldn't wait for it to load again.
                body["keep_alive"] = json!(KEEP_LOADED);
                // A thinking model's reasoning would eat the answer's room,
                // spill into prose, or break JSON: ask for the answer alone.
                if thinks {
                    body["think"] = json!(false);
                }
                "/api/chat"
            }
            Provider::Cloud { service: CloudService::OpenAi, .. } => {
                set_opt(&mut body, "max_tokens", max_tokens);
                match output {
                    Output::Schema(s) => {
                        body["response_format"] =
                            json!({ "type": "json_schema", "json_schema": { "name": s.name, "strict": true, "schema": s.schema } })
                    }
                    Output::AnyJson => body["response_format"] = json!({ "type": "json_object" }),
                    Output::Text => {}
                }
                "/chat/completions"
            }
            Provider::Cloud { service: CloudService::Anthropic, .. } => {
                // Anthropic takes the system prompt separately and requires max_tokens.
                let (system, rest) = split_system(req.messages);
                body["messages"] = json!(rest);
                body["max_tokens"] = json!(max_tokens.unwrap_or(4096));
                set_opt(&mut body, "system", system);
                // No JSON mode: force a single tool call whose input is the answer.
                if let Output::Schema(s) = output {
                    body["tools"] = json!([{ "name": ANSWER_TOOL, "description": format!("Give the {} as structured data.", s.name.replace('_', " ")), "input_schema": s.schema }]);
                    body["tool_choice"] = json!({ "type": "tool", "name": ANSWER_TOOL });
                }
                "/messages"
            }
        };
        if self.is_cloud() {
            set_opt(&mut body, "temperature", opt("temperature"));
            set_opt(&mut body, "top_p", opt("top_p"));
        }
        (http.post(format!("{}{path}", self.base())).json(&body), path)
    }

    /// Non-streaming call; returns the assistant's text (JSON text when a
    /// schema was given).
    pub async fn chat_once(&self, http: &reqwest::Client, req: ChatRequest<'_>) -> Result<String> {
        let (options, thinks) = self.fit(http, &req).await?;
        let req = ChatRequest { options: &options, ..req };
        let output = req.schema.map_or(Output::Text, Output::Schema);
        let ask = || async {
            match (self, output) {
                (Provider::Ollama { .. }, Output::Schema(_)) => self.ollama_json(http, &req, output, thinks).await,
                _ => {
                    let (rb, what) = self.chat_request(http, &req, false, output, thinks);
                    Ok(self.send(rb, what).await?.json().await?)
                }
            }
        };
        let data: Value = match ask().await {
            Ok(data) => data,
            // Many OpenAI-compatible servers only know plain JSON mode and
            // reject `json_schema`; ask again in that mode.
            Err(Error::Upstream(msg)) if self.rejects_schema(&msg) && matches!(output, Output::Schema(_)) => {
                let (rb, what) = self.chat_request(http, &req, false, Output::AnyJson, thinks);
                self.send(rb, what).await?.json().await?
            }
            Err(Error::Upstream(msg)) if msg.contains(REPEAT_ABORT) && !self.is_cloud() => {
                tracing::debug!(model = req.model, "Ollama gave up on a repeat; asking again");
                ask().await?
            }
            Err(e) => return Err(e),
        };
        if let (Provider::Ollama { .. }, Some(n)) = (self, data["prompt_eval_count"].as_u64()) {
            self.heard(req.model, n, prompt_tokens(req.messages, req.schema));
        }
        // A cut-off JSON answer can't be parsed; say why instead of letting
        // it turn into an empty result.
        let truncated = match self {
            Provider::Ollama { .. } => data["done_reason"] == "length",
            Provider::Cloud { service: CloudService::OpenAi, .. } => data["choices"][0]["finish_reason"] == "length",
            Provider::Cloud { service: CloudService::Anthropic, .. } => data["stop_reason"] == "max_tokens",
        };
        if truncated {
            return Err(Error::Upstream("Couldn't finish the answer: the model ran out of room. Try again, or use a bigger model.".into()));
        }
        Ok(without_thinking(&match self {
            Provider::Ollama { .. } => without_image_token(&s(&data["message"], "content"), false),
            Provider::Cloud { service: CloudService::OpenAi, .. } => s(&data["choices"][0]["message"], "content"),
            Provider::Cloud { service: CloudService::Anthropic, .. } => {
                match arr_ref(&data, "content").iter().find(|c| c["type"] == "tool_use") {
                    Some(tool) => tool["input"].to_string(),
                    None => arr_ref(&data, "content").iter().filter(|c| c["type"] == "text").map(|c| s(c, "text")).collect(),
                }
            }
        }))
    }

    /// A structured answer from Ollama, streamed so that it can be cut at a
    /// [spill](spill_at): the model has finished and only the grammar keeps
    /// it writing. Dropping the stream ends the request, which stops the
    /// model. Comes back in the shape of Ollama's unstreamed answer.
    async fn ollama_json(&self, http: &reqwest::Client, req: &ChatRequest<'_>, output: Output<'_>, thinks: bool) -> Result<Value> {
        let (rb, what) = self.chat_request(http, req, true, output, thinks);
        let mut upstream = self.send(rb, what).await?.bytes_stream();
        let (mut lines, mut text, mut last) = (LineBuffer::default(), String::new(), Value::Null);
        let mut read = |line: &str| -> Result<bool> {
            let Ok(v) = serde_json::from_str::<Value>(line) else { return Ok(false) };
            if let Some(e) = error_detail(&v) {
                return Err(Error::Upstream(format!("Ollama {what}: {e}")));
            }
            text.push_str(&without_image_token(&s(&v["message"], "content"), true));
            if v["done"] == true {
                last = v;
            }
            Ok(spill_at(&text).is_some())
        };
        let mut spilled = false;
        'reading: while let Some(chunk) = upstream.next().await {
            for line in lines.push(&chunk?) {
                spilled = read(&line)?;
                if spilled {
                    break 'reading;
                }
            }
        }
        // The last line may come without its newline.
        if !spilled && let Some(line) = lines.finish() {
            read(&line)?;
        }
        if let Some(at) = spill_at(&text) {
            tracing::debug!(model = req.model, "cut a structured answer at a spill");
            text.truncate(at);
            text = closed(&text).unwrap_or(text);
            last = json!({ "done_reason": "stop" });
        }
        if let Ok(mut v) = serde_json::from_str::<Value>(&text) {
            unspill(&mut v);
            text = v.to_string();
        }
        last["message"] = json!({ "role": "assistant", "content": text });
        Ok(last)
    }

    /// Whether a failed request looks like an OpenAI-compatible server
    /// turning down `json_schema` (a 400 or 422 from the chat endpoint).
    fn rejects_schema(&self, msg: &str) -> bool {
        matches!(self, Provider::Cloud { service: CloudService::OpenAi, .. })
            && (msg.contains("/chat/completions 400") || msg.contains("/chat/completions 422"))
    }

    /// Get a local model ready for `req`: loaded, with the window `req`
    /// will be given (a different one would make Ollama load it again), and
    /// the prompt read, so `req` itself only reads what has changed since.
    /// One token is asked for and thrown away. The cloud has nothing to warm.
    pub async fn warm(&self, http: &reqwest::Client, req: ChatRequest<'_>) -> Result<()> {
        if self.is_cloud() {
            return Ok(());
        }
        let (mut options, thinks) = self.fit(http, &req).await?;
        options["num_predict"] = json!(1);
        let req = ChatRequest { options: &options, ..req };
        let (rb, what) = self.chat_request(http, &req, false, Output::Text, thinks);
        self.send(rb, what).await?;
        Ok(())
    }

    /// Download `model` into Ollama, calling `on` with each line of its
    /// progress (`{status, total, completed}`).
    pub async fn pull(&self, http: &reqwest::Client, model: &str, mut on: impl FnMut(&Value)) -> Result<()> {
        if self.is_cloud() {
            return Err(Error::BadRequest("Only local models are installed here; cloud models are already there.".into()));
        }
        let rb = http.post(format!("{}/api/pull", self.base())).json(&json!({ "model": model, "stream": true }));
        let r = self.send(rb, "/api/pull").await?;
        let mut upstream = r.bytes_stream();
        let mut lines = LineBuffer::default();
        let mut read = |line: &str| {
            let Ok(v) = serde_json::from_str::<Value>(line) else { return Ok(()) };
            if let Some(e) = v.get("error").and_then(Value::as_str) {
                return Err(Error::Upstream(format!("Ollama couldn't install {model}: {e}")));
            }
            on(&v);
            Ok(())
        };
        while let Some(chunk) = upstream.next().await {
            for line in lines.push(&chunk?) {
                read(&line)?;
            }
        }
        // The last line may come without its newline.
        lines.finish().map_or(Ok(()), |line| read(&line))
    }

    /// Streaming call; yields Ollama-shaped NDJSON lines.
    pub async fn chat_stream(&self, http: &reqwest::Client, req: ChatRequest<'_>) -> Result<ByteStream> {
        let (options, thinks) = self.fit(http, &req).await?;
        let req = ChatRequest { options: &options, ..req };
        let (rb, what) = self.chat_request(http, &req, true, Output::Text, thinks);
        let r = self.send(rb, what).await?;
        Ok(match self {
            Provider::Ollama { .. } => {
                let (me, model, estimated) = (self.clone(), req.model.to_string(), prompt_tokens(req.messages, req.schema));
                r.bytes_stream()
                    .map(move |c| {
                        if let Some(n) = c.as_deref().ok().and_then(counted) {
                            me.heard(&model, n, estimated);
                        }
                        // Each line is JSON, so the break goes in escaped.
                        c.map(|b| match std::str::from_utf8(&b) {
                            Ok(t) if t.contains(IMAGE_TOKEN) => Bytes::from(without_image_token(t, true)),
                            _ => b,
                        })
                        .map_err(Error::from)
                    })
                    .boxed()
            }
            Provider::Cloud { service: CloudService::OpenAi, .. } => ndjson_from_sse(r, |j| j["choices"][0]["delta"]["content"].as_str()),
            Provider::Cloud { service: CloudService::Anthropic, .. } => ndjson_from_sse(r, |j| {
                (j["type"] == "content_block_delta" && j["delta"]["type"] == "text_delta").then(|| j["delta"]["text"].as_str()).flatten()
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_provider_never_shows_its_key() {
        let p = Provider::Cloud { service: CloudService::OpenAi, base: "https://example.org".into(), key: "sk-garret-1868".into() };
        let shown = format!("{p:?}");
        assert!(!shown.contains("sk-garret") && shown.contains("(hidden)"), "{shown}");
    }

    #[test]
    fn reasoning_left_in_an_answer_is_taken_out() {
        assert_eq!(without_thinking("<think>Hmm, JSON.</think>\n{\"a\":1}"), "{\"a\":1}");
        assert_eq!(without_thinking("weighed it</think> {\"a\":1}"), "{\"a\":1}");
        assert_eq!(without_thinking("{\"a\":\"<think>\"}"), "{\"a\":\"<think>\"}", "an unclosed tag is left alone");
    }

    #[test]
    fn an_answer_stopped_at_a_spill_is_finished_as_meant() {
        // What Ollama hands back after stopping at `”}`: the stop text taken off.
        let summary = "{\"summary\":\"Jo finds the key\u{2019}s purpose.";
        assert_eq!(closed(summary).as_deref(), Some("{\"summary\":\"Jo finds the key\u{2019}s purpose.\"}"));
        let nested = r#"{"facts":["Jo keeps the garret."],"issues":[{"quote":"Meg left.","problem":"She stays"#;
        let v: Value = serde_json::from_str(&closed(nested).unwrap()).unwrap();
        assert_eq!(v["issues"][0]["problem"], "She stays");
        assert_eq!(closed(r#"{"a":"say \"hi"#).as_deref(), Some(r#"{"a":"say \"hi"}"#), "an escaped quote is text");
        assert_eq!(closed(r#"{"a":"#), None, "a key with no value isn't guessed at");
    }

    #[test]
    fn a_string_ends_where_an_unpaired_curly_quote_tried_to_end_it() {
        // gemma3:4b's what-if: a second made-up string inside the first.
        let mut v = json!({ "what": "a seashell.\u{201d}  \u{201c}This confirms it.\u{201d} } ,  {   " });
        unspill(&mut v);
        assert_eq!(v["what"], "a seashell.");
        let dialogue = "\u{201c}Go.\u{201d} \u{201c}No.\u{201d} Jo, said Meg, ran.";
        assert_eq!(unspilled_string(dialogue), dialogue, "paired quotes are dialogue");
        assert_eq!(unspilled_string("the flood.\u{201d} \u{201c}As she"), "the flood.");
        assert_eq!(unspilled_string("Beth\u{2019}s \u{2018}memory,\u{2019} it."), "Beth\u{2019}s \u{2018}memory,\u{2019} it.");
    }

    #[test]
    fn a_spill_is_a_closing_quote_then_a_bracket_whatever_the_gap() {
        assert_eq!(spill_at("{\"a\":\"purpose.\u{201d}} 223 words."), Some(14));
        assert_eq!(spill_at("{\"a\":\"map.\u{201d} \u{a0}} ,"), Some(10), "a no-break space too");
        assert_eq!(spill_at("[\"x\u{201d}\n  ]"), Some(3));
        assert_eq!(spill_at("{\"a\":\"\u{201c}Go,\u{201d} said Jo. "), None, "dialogue in a string");
        assert_eq!(spill_at("{\"a\":\"end.\u{201d}  "), None, "not until the bracket comes");
    }
    #[test]
    fn gemma_image_token_is_a_paragraph_break() {
        let said = "Beth stayed. <start_of_image>Jo left.";
        assert_eq!(without_image_token(said, false), "Beth stayed.\n\nJo left.");
        let json: Value = serde_json::from_str(&format!("{{\"text\":\"{}\"}}", without_image_token(said, true))).unwrap();
        assert_eq!(json["text"], "Beth stayed.\n\nJo left.", "still valid JSON");
        assert_eq!(without_image_token("plain", true), "plain");
    }

    #[test]
    fn windows_fit_the_request_grow_in_steps_and_never_shrink() {
        assert_eq!(window(1000, 0, None), 4096, "never below the smallest");
        assert_eq!(window(5000, 0, None), 8192);
        assert_eq!(window(5000, 16384, None), 16384, "a window already open stays, so the model isn't reloaded");
        assert_eq!(window(20000, 0, Some(24000)), 24000, "within the limit");
        assert_eq!(tokens("seven chars"), 4);
    }

    #[test]
    fn the_estimate_learns_from_what_ollama_counts() {
        assert_eq!(raised(0.0, 700, 1000), 0.7, "the first count sets it, below one too");
        assert_eq!(raised(0.7, 300, 1000), 0.7, "a low count (an older Ollama, cached) says nothing");
        assert_eq!(raised(0.7, 1200, 1000), 1.2);
        assert_eq!(raised(1.2, 9000, 1000), RATIO_RANGE.1, "never past the most");
        assert_eq!(raised(0.0, 100, 1000), RATIO_RANGE.0, "nor under the least");
        assert_eq!(raised(1.1, 0, 1000), 1.1);
        let last = br#"{"model":"g","done":true,"done_reason":"stop","prompt_eval_count":1834,"eval_count":12}"#;
        assert_eq!(counted(last), Some(1834));
        assert_eq!(counted(br#"{"message":{"content":"hi"},"done":false}"#), None);
    }

    #[test]
    fn host_resolution() {
        assert_eq!(resolve_ollama_host(""), "http://127.0.0.1:11434");
        assert_eq!(resolve_ollama_host("0.0.0.0"), "http://127.0.0.1:11434");
        assert_eq!(resolve_ollama_host("localhost:9000"), "http://127.0.0.1:9000");
        assert_eq!(resolve_ollama_host("https://ollama.lan/"), "https://ollama.lan:11434");
        assert_eq!(resolve_ollama_host("http://ollama:11434"), "http://ollama:11434");
        assert_eq!(resolve_ollama_host("[::]:5"), "http://127.0.0.1:5");
    }

    #[test]
    fn routing() {
        let s = Settings::default();
        assert!(matches!(provider_for("llama3", &s, None), Ok(Provider::Ollama { .. })));
        assert!(provider_for("cloud:gpt", &s, None).is_err());
        let s2 = Settings::from_value(&json!({ "cloud": { "enabled": true, "service": "anthropic", "apiKey": "k", "baseUrl": "" } }));
        assert!(matches!(provider_for("cloud:claude", &s2, None), Ok(Provider::Cloud { service: CloudService::Anthropic, .. })));
        assert!(provider_for("", &s2, None).is_err());
    }
}
