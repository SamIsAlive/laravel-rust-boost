//! Centralized constants, environment variable keys, upstream endpoints,
//! filesystem layout conventions, and safety bounds for `laravel-rust-boost`.
//!
//! Keeping all magic strings and tuning knobs in one module makes automated
//! maintenance and upstream adjustments safe and predictable.

pub const APP_NAME: &str = "laravel-rust-boost";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Supported MCP JSON-RPC protocol versions (newest preferred).
pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
pub const MCP_SUPPORTED_PROTOCOLS: &[&str] = &["2025-03-26", "2024-11-05"];

/// Default upstream GitHub coordinates for Laravel for Rust.
pub const UPSTREAM_DEFAULT_BRANCH: &str = "0.x";
pub const UPSTREAM_RUST_APP_REPO: &str = "laravel/rust";
pub const UPSTREAM_RUST_FRAMEWORK_REPO: &str = "laravel/rust-framework";
pub const UPSTREAM_CRATE_NAME: &str = "laravel-rust";

pub const GITHUB_API_BASE: &str = "https://api.github.com";
pub const GITHUB_ARCHIVE_BASE: &str = "https://github.com";
pub const CRATES_IO_API_BASE: &str = "https://crates.io/api/v1/crates";
pub const HTTP_USER_AGENT: &str =
    "laravel-rust-boost/0.1 (+https://github.com/laravel/rust-framework)";

/// Environment variable keys (documented in PROJECT_SPEC.md & README.md).
pub const ENV_DATA_DIR: &str = "LARAVEL_RUST_BOOST_DATA_DIR";
pub const ENV_CODEX_HOME: &str = "CODEX_HOME";
pub const ENV_CLAUDE_HOME: &str = "CLAUDE_HOME";
pub const ENV_UPSTREAM_BRANCH: &str = "LARAVEL_RUST_BOOST_BRANCH";
pub const ENV_POLL_INTERVAL_SECS: &str = "LARAVEL_RUST_BOOST_POLL_SECS";
pub const ENV_MAX_BACKOFF_SECS: &str = "LARAVEL_RUST_BOOST_MAX_BACKOFF_SECS";
pub const ENV_GITHUB_TOKEN: &str = "LARAVEL_RUST_BOOST_GITHUB_TOKEN";
pub const ENV_PROJECT_ROOT: &str = "LARAVEL_RUST_BOOST_PROJECT";
pub const ENV_RUNTIME_MODE: &str = "LARAVEL_RUST_BOOST_RUNTIME";
pub const ENV_MIRROR_TARGET: &str = "LARAVEL_RUST_BOOST_MIRROR";
pub const ENV_DEBUG: &str = "LARAVEL_RUST_BOOST_DEBUG";

/// Per-project `.env.mcp` configuration keys (shared convention with PHP Boost wrapper).
pub const ENV_MCP_FILE: &str = ".env.mcp";
pub const KEY_MCP_SERVICE: &str = "MCP_SERVICE";
pub const KEY_MCP_COMPOSE_FILE: &str = "MCP_COMPOSE_FILE";
pub const KEY_MCP_WORKDIR: &str = "MCP_WORKDIR";
pub const KEY_MCP_DB_SERVICE: &str = "MCP_DB_SERVICE";

/// Relative paths inside data directory and client homes.
pub const DEFAULT_DATA_SUBDIR: &str = ".local/share/laravel-rust-boost";
pub const DEFAULT_CODEX_SUBDIR: &str = ".codex";
pub const DEFAULT_CLAUDE_SUBDIR: &str = ".claude";
pub const CODEX_SKILLS_SUBDIR: &str = "skills";
pub const CODEX_DOCS_MIRROR_SUBDIR: &str = "references/laravel-rust-docs";

pub const DATA_DOCS_SUBDIR: &str = "docs";
pub const DATA_SKILLS_SUBDIR: &str = "skills";
pub const DATA_INDEX_DB_FILE: &str = "index.sqlite";
pub const DATA_STATE_FILE: &str = "sync-state.json";
pub const DOCS_METADATA_FILE: &str = "SYNC_METADATA.txt";

/// Project-relative paths.
pub const PROJECT_AGENTS_SKILLS_DIR: &str = ".agents/skills";
pub const PROJECT_DOCS_PATH_SCRIPT: &str =
    ".agents/skills/writing-laravel-rust-apps/scripts/docs-path.sh";
pub const PROJECT_MIGRATIONS_DIR: &str = "database/migrations";
pub const PROJECT_MODELS_DIR: &str = "src/models";
pub const PROJECT_ROUTES_DIR: &str = "src/routes";

/// Daemon polling and HTTP timeout defaults.
pub const DEFAULT_POLL_INTERVAL_SECS: u64 = 1800; // 30 minutes (ETag-aware, very light on GitHub API)
pub const MIN_POLL_INTERVAL_SECS: u64 = 60;
pub const DEFAULT_MAX_BACKOFF_SECS: u64 = 3600;
pub const HTTP_TIMEOUT_SECS: u64 = 30;
pub const DOCKER_CMD_TIMEOUT_SECS: u64 = 120;

/// Search, log, and SQL safety bounds.
pub const DEFAULT_SEARCH_LIMIT: usize = 8;
pub const MAX_SEARCH_LIMIT: usize = 25;
pub const MAX_CHUNK_CHARS: usize = 3200;
pub const DEFAULT_LOG_LINES: usize = 120;
pub const MAX_LOG_LINES: usize = 500;
pub const MAX_SQL_RESULT_BYTES: usize = 64 * 1024;
pub const MAX_DOC_READ_BYTES: usize = 96 * 1024;

/// Default Compose service names discovered when `.env.mcp` does not override them.
pub const DEFAULT_APP_SERVICES: &[&str] = &["app", "backend", "api", "web"];
pub const DEFAULT_DB_SERVICES: &[&str] = &["db", "postgres", "postgresql", "mysql", "mariadb"];

/// Read-only SQL statement prefixes allowed by `database_query`.
pub const ALLOWED_READONLY_SQL_PREFIXES: &[&str] = &[
    "SELECT", "WITH", "EXPLAIN", "SHOW", "DESCRIBE", "DESC", "PRAGMA",
];

/// Forbidden SQL keywords inside read-only queries (word-boundary checked).
pub const FORBIDDEN_SQL_KEYWORDS: &[&str] = &[
    "INSERT", "UPDATE", "DELETE", "DROP", "ALTER", "TRUNCATE", "CREATE", "REPLACE", "GRANT",
    "REVOKE", "ATTACH", "DETACH", "VACUUM", "COPY", "CALL", "DO",
];
