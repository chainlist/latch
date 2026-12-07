use serde::{Serialize, Serializer};

/// Errors returned to the frontend. They serialize as `{ kind, message }` so
/// the UI can show a readable message and decide whether a retry makes sense.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Validation(String),
    #[error("Not found: {0}")]
    NotFound(String),
    /// The state changed under the request (stale revision, unsafe undo).
    #[error("{0}")]
    Conflict(String),
    /// The extraction provider is missing, failed or answered something unusable.
    #[error("{0}")]
    Provider(String),
    #[error("File system error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Data format error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn kind(&self) -> &'static str {
        match self {
            AppError::Db(_) => "database",
            AppError::Validation(_) => "validation",
            AppError::NotFound(_) => "not_found",
            AppError::Conflict(_) => "conflict",
            AppError::Provider(_) => "provider",
            AppError::Io(_) => "io",
            AppError::Json(_) => "format",
            AppError::Internal(_) => "internal",
        }
    }
}

pub fn invalid(message: impl Into<String>) -> AppError {
    AppError::Validation(message.into())
}

pub fn not_found(what: impl Into<String>) -> AppError {
    AppError::NotFound(what.into())
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Wire<'a> {
            kind: &'a str,
            message: String,
        }
        Wire { kind: self.kind(), message: self.to_string() }.serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
