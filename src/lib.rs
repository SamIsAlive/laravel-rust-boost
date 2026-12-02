//! `laravel-rust-boost` library modules.
//!
//! Organized by clear domain boundaries for maintainability and automated upkeep:
//! - `constants`: centralized defaults, env keys, URLs, and safety bounds
//! - `config`: typed runtime configuration
//! - `error`: typed error hierarchy
//! - `types`: shared serializable DTOs
//! - `storage`: atomic state persistence
//! - `indexer`: Markdown heading-aware chunking & SQLite FTS5 BM25 search
//! - `sync`: ETag/SHA-aware upstream GitHub & crates.io sync pipeline
//! - `project`: strict project boundary detection, Cargo parsing, skills & guidelines
//! - `docker`: scoped `docker compose exec -T` container introspection
//! - `daemon`: continuous background sync runner with graceful shutdown
//! - `mcp`: JSON-RPC 2.0 MCP stdio server, tool registry, and resource providers

pub mod config;
pub mod constants;
pub mod daemon;
pub mod docker;
pub mod error;
pub mod indexer;
pub mod mcp;
pub mod project;
pub mod runtime;
pub mod storage;
pub mod sync;
pub mod types;
