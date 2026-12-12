use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Every error carries a stable `code` on the wire so clients can react to
/// the kind of failure without matching on message text.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    BadRequest(String),
    /// The provider answered, but not usefully.
    #[error("{0}")]
    Upstream(String),
    /// The provider says it doesn't have the requested model.
    #[error("The model {0} isn't installed.")]
    ModelMissing(String),
    /// A request bigger than the model's context can take.
    #[error("{0}")]
    TooLong(String),
    /// Nothing answered at the provider's address.
    #[error("{0}")]
    Unreachable(String),
    /// A save based on an old version of a file that has changed since.
    /// Carries the file's current version and content, so the author can
    /// choose between the two.
    #[error("This was changed somewhere else since you opened it.")]
    Conflict { version: String, current: Value },
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    /// Work on another thread that panicked or was lost: a bug, not the
    /// author's doing, kept with its cause for the log.
    #[error("Something went wrong inside Sagaloom ({0}).")]
    Internal(#[from] tokio::task::JoinError),
}

impl Error {
    pub fn status(&self) -> StatusCode {
        match self {
            Error::NotFound(_) => StatusCode::NOT_FOUND,
            Error::Conflict { .. } => StatusCode::CONFLICT,
            Error::BadRequest(_) | Error::Zip(_) => StatusCode::BAD_REQUEST,
            Error::TooLong(_) => StatusCode::PAYLOAD_TOO_LARGE,
            Error::Upstream(_) | Error::ModelMissing(_) | Error::Unreachable(_) => StatusCode::BAD_GATEWAY,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Error::NotFound(_) => "not_found",
            Error::Conflict { .. } => "conflict",
            Error::BadRequest(_) | Error::Zip(_) => "bad_request",
            Error::Upstream(_) => "upstream",
            Error::TooLong(_) => "too_long",
            Error::ModelMissing(_) => "model_missing",
            Error::Unreachable(_) => "unreachable",
            _ => "internal",
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let status = self.status();
        if status.is_server_error() && status != StatusCode::BAD_GATEWAY {
            tracing::error!("{self}");
        }
        let mut body = json!({ "error": self.to_string(), "code": self.code() });
        match &self {
            Error::ModelMissing(model) => body["model"] = json!(model),
            Error::Conflict { version, current } => {
                body["version"] = json!(version);
                body["current"] = current.clone();
            }
            _ => {}
        }
        (status, axum::Json(body)).into_response()
    }
}
