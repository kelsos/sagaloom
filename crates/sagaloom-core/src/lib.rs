//! Sagaloom core: everything both hosts share.
//!
//! The desktop app (Tauri) and the self-hosted server (Docker) are thin shells
//! around [`api::router`]. The server puts it behind a TCP listener; the desktop
//! app calls it in-process over IPC. Either way the same handlers run against
//! the same on-disk book format.

pub mod api;
pub mod design;
pub mod domain;
pub mod error;
pub mod format;
pub mod io;
pub mod json;
pub mod kinds;
pub mod model;
pub mod plan;
pub mod review;
pub mod store;
pub mod writing;

use std::path::PathBuf;
use std::sync::Arc;

pub use error::{Error, Result};

/// Which shell is hosting the core. The UI uses this to pick upload/download
/// paths that work in a browser versus a webview.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HostMode {
    Server,
    Desktop,
}

#[derive(Clone, Debug)]
pub struct Config {
    /// Folder holding one sub-folder per book.
    pub books_dir: PathBuf,
    /// settings.json, by default beside the books folder.
    pub settings_path: PathBuf,
    /// Ollama address from the environment, used when settings leave it blank.
    pub ollama_env: Option<String>,
    pub mode: HostMode,
}

/// An environment variable, treating blank as unset.
pub fn env_var(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.trim().is_empty())
}

/// One of this app's settings from the environment: `SAGALOOM_<name>`.
pub fn setting(name: &str) -> Option<String> {
    env_var(&format!("SAGALOOM_{name}"))
}

impl Config {
    /// The configuration both hosts share: `SAGALOOM_DATA` (else
    /// `default_data`), `SAGALOOM_BOOKS` to point at a books folder elsewhere,
    /// and `OLLAMA_HOST`.
    pub fn from_env(default_data: impl Into<PathBuf>, mode: HostMode) -> Self {
        let data = setting("DATA").map(PathBuf::from).unwrap_or_else(|| default_data.into());
        let mut config = Self::from_data_dir(data, mode);
        if let Some(books) = setting("BOOKS") {
            config.books_dir = PathBuf::from(books);
        }
        config
    }

    /// Lay out a data directory: `<data>/books/` and
    /// `<data>/settings.json`.
    pub fn from_data_dir(data: impl Into<PathBuf>, mode: HostMode) -> Self {
        let data = data.into();
        Self { books_dir: data.join("books"), settings_path: data.join("settings.json"), ollama_env: env_var("OLLAMA_HOST"), mode }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub store: Arc<store::Store>,
    pub http: reqwest::Client,
    pub config: Arc<Config>,
    /// Wiki pages read this run, with what the model made of them.
    pub wiki: Arc<io::wiki::Cache>,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        // A model on a slow machine can think for minutes before its first
        // word, so the read timeout is long; one that stops answering
        // altogether still lets the request go in the end.
        let http = reqwest::Client::builder()
            .user_agent(concat!("sagaloom/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(std::time::Duration::from_secs(10))
            .read_timeout(std::time::Duration::from_secs(15 * 60))
            .build()
            .expect("http client");
        Self {
            store: Arc::new(store::Store::new(config.books_dir.clone(), config.settings_path.clone())),
            http,
            config: Arc::new(config),
            wiki: Arc::default(),
        }
    }
}
