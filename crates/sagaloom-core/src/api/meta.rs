//! What the server is, whether the model is reachable, and the settings.

use super::extract::Json;
use super::{ApiResult, env_host};
use crate::model::providers::{self, Provider};
use crate::store::{default_settings, redact_settings};
use crate::{AppState, Result, format};
use axum::extract::State;
use serde_json::{Value, json};

/// Lets the UI know which host it's talking to.
pub(super) async fn info(State(st): State<AppState>) -> Json<Value> {
    Json(json!({
        "name": "sagaloom", "version": env!("CARGO_PKG_VERSION"),
        "formatVersion": format::CURRENT, "mode": st.config.mode,
    }))
}

/// Provider health and the model list in one call. Each provider is asked
/// once (its model list doubles as the health check), local and cloud in
/// parallel.
pub(super) async fn status(State(st): State<AppState>) -> Json<Value> {
    let settings = st.store.settings().await;
    let host = providers::ollama_base(&settings, env_host(&st));
    let local = Provider::Ollama { base: host.clone() };
    let cloud = providers::cloud_provider(&settings);
    let (local_models, cloud_models) = tokio::join!(local.list_models(&st.http), async {
        match &cloud {
            Some(p) => Some(p.list_models(&st.http).await),
            None => None,
        }
    });
    let mut models = Vec::new();
    let mut take = |r: Result<Vec<Value>>| match r {
        Ok(m) => {
            models.extend(m);
            String::new()
        }
        Err(e) => e.to_string(),
    };
    let reason = take(local_models);
    let cloud_health = match cloud_models {
        None => json!({ "enabled": false }),
        Some(r) => {
            let reason = take(r);
            json!({ "enabled": true, "service": settings.cloud.service, "ok": reason.is_empty(), "reason": reason })
        }
    };
    Json(json!({
        "health": { "ollama": reason.is_empty(), "reason": reason, "host": host, "cloud": cloud_health },
        "models": models,
    }))
}

pub(super) async fn get_settings(State(st): State<AppState>) -> Json<Value> {
    Json(redact_settings(&st.store.get_settings().await))
}

pub(super) async fn save_settings(State(st): State<AppState>, Json(body): Json<Value>) -> ApiResult {
    Ok(Json(redact_settings(&st.store.save_settings(&body).await?)))
}

pub(super) async fn reset_settings(State(st): State<AppState>) -> ApiResult {
    Ok(Json(redact_settings(&st.store.save_settings(&default_settings()).await?)))
}
