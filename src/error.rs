//! Typed error hierarchy for `laravel-rust-boost`.
//!
//! Preserves root causes across filesystem, HTTP, SQLite, Docker, and MCP layers
//! without leaking secrets or silently masking failures.

use thiserror::Error;

pub type BoostResult<T> = Result<T, BoostError>;

#[derive(Debug, Error)]
pub enum BoostError {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("TOML parse error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("SQLite index error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("upstream HTTP error: {0}")]
    Http(String),

    #[error("upstream sync error: {0}")]
    Sync(String),

    #[error("project resolution error: {0}")]
    Project(String),

    #[error("docker execution error: {0}")]
    Docker(String),

    #[error("invalid tool argument: {0}")]
    InvalidInput(String),

    #[error("safety policy rejected operation: {0}")]
    PolicyRejected(String),

    #[error("resource not found: {0}")]
    NotFound(String),
}
