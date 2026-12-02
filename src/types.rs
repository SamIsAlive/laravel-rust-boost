//! Shared domain DTOs serialized across state persistence, indexing, project
//! introspection, and MCP responses.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Tracks upstream commit SHAs, ETags, crate release metadata, and health
/// across daemon iterations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncState {
    pub branch: String,
    pub last_check_utc: Option<String>,
    pub last_sync_utc: Option<String>,
    pub last_error: Option<String>,
    pub consecutive_failures: u32,
    pub rust_app_sha: Option<String>,
    pub rust_app_etag: Option<String>,
    pub rust_framework_sha: Option<String>,
    pub rust_framework_etag: Option<String>,
    pub latest_crate_version: Option<String>,
    pub docs_count: usize,
    pub indexed_chunks: usize,
    pub skills_installed: Vec<String>,
}

/// Summary returned by a single sync run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncReport {
    pub changed: bool,
    pub branch: String,
    pub rust_app_sha: Option<String>,
    pub rust_framework_sha: Option<String>,
    pub latest_crate_version: Option<String>,
    pub docs_count: usize,
    pub indexed_chunks: usize,
    pub skills_count: usize,
    pub synced_at_utc: String,
}

/// A heading-scoped chunk extracted from a Laravel for Rust Markdown guide.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocChunk {
    pub file_name: String,
    pub doc_title: String,
    pub section_heading: String,
    pub anchor: String,
    pub content: String,
    pub source_scope: String,
}

/// Ranked BM25 search hit returned by the FTS5 store.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub file_name: String,
    pub doc_title: String,
    pub section_heading: String,
    pub anchor: String,
    pub snippet: String,
    pub score: f64,
    pub source_scope: String,
}

/// Compact metadata describing an indexed Markdown guide.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocSummary {
    pub file_name: String,
    pub doc_title: String,
    pub section_count: usize,
    pub source_scope: String,
}

/// Resolved Laravel for Rust project context for the active MCP session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectContext {
    pub project_root: PathBuf,
    pub resolution_source: String,
    pub has_cargo_toml: bool,
    pub has_laravel_rust_dep: bool,
    pub package_name: Option<String>,
    pub laravel_rust_spec: Option<String>,
    pub laravel_rust_locked_version: Option<String>,
    pub enabled_features: Vec<String>,
    pub compose_file: Option<PathBuf>,
    pub app_service: Option<String>,
    pub db_service: Option<String>,
    pub workdir: Option<String>,
    pub project_skills_dir: Option<PathBuf>,
}

/// Skill descriptor resolved from project `.agents/skills/` or global `~/.codex/skills/`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillDescriptor {
    pub name: String,
    pub description: String,
    pub origin: String,
    pub path: PathBuf,
}

/// Guideline descriptor from repository `guidelines/*.md`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuidelineDescriptor {
    pub name: String,
    pub path: PathBuf,
}
