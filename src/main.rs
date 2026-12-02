//! Thin CLI entrypoint for `laravel-rust-boost`.
//!
//! Subcommands:
//! - `mcp`    — Run the JSON-RPC 2.0 MCP stdio server (used by Codex)
//! - `daemon` — Run the continuous background upstream sync & reindex loop
//! - `sync`   — Run a single upstream sync + FTS5 reindex pass
//! - `doctor` — Print diagnostics about index, daemon state, skills, and project target
//! - `search` — Run a quick CLI BM25 query against the indexed documentation

use clap::{Parser, Subcommand};
use laravel_rust_boost::config::AppConfig;
use laravel_rust_boost::constants::{APP_NAME, APP_VERSION, DEFAULT_SEARCH_LIMIT};
use laravel_rust_boost::daemon::runner::run_daemon;
use laravel_rust_boost::error::BoostResult;
use laravel_rust_boost::indexer::store::IndexStore;
use laravel_rust_boost::mcp::server::run_stdio_server;
use laravel_rust_boost::project::detect::resolve_project;
use laravel_rust_boost::project::skills::{discover_guidelines, discover_skills};
use laravel_rust_boost::storage::state::load_state;
use laravel_rust_boost::sync::pipeline::{UPSTREAM_INDEX_SCOPE, run_sync};
use serde_json::json;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Parser)]
#[command(name = APP_NAME, version = APP_VERSION, about = "Laravel for Rust Boost MCP server & continuous sync daemon")]
struct Cli {
    /// Explicit Laravel for Rust project root override
    #[arg(long, global = true)]
    project: Option<PathBuf>,

    /// Data directory for docs, skills cache, sync state, and FTS5 SQLite index
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,

    /// Enable verbose diagnostic logs on stderr
    #[arg(long, global = true)]
    debug: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Start the MCP JSON-RPC 2.0 server over stdio
    Mcp,

    /// Start the continuous Rust background updater daemon
    Daemon {
        /// Poll interval in seconds (minimum 60, default 1800)
        #[arg(long)]
        poll_secs: Option<u64>,

        /// Force a full re-download and reindex on startup
        #[arg(long)]
        force_initial: bool,
    },

    /// Execute a single upstream sync and rebuild the FTS5 index if needed
    Sync {
        /// Force re-download and reindex even when commit SHAs match
        #[arg(long)]
        force: bool,
    },

    /// Inspect daemon state, index health, skills, guidelines, and project resolution
    Doctor,

    /// Search indexed Laravel for Rust docs directly from the terminal
    Search {
        /// Query string (supports Rust macros and traits)
        query: String,

        /// Optional guide filename filter (e.g. 'routing', 'models.md')
        #[arg(long)]
        topic: Option<String>,

        /// Maximum results (default 8)
        #[arg(long, default_value_t = DEFAULT_SEARCH_LIMIT)]
        limit: usize,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let poll_secs = match &cli.command {
        Command::Daemon { poll_secs, .. } => *poll_secs,
        _ => None,
    };

    let config = match AppConfig::from_env(cli.project, cli.data_dir, poll_secs, cli.debug) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[{APP_NAME}] configuration error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let result = match cli.command {
        Command::Mcp => run_stdio_server(&config),
        Command::Daemon { force_initial, .. } => run_daemon(&config, force_initial),
        Command::Sync { force } => run_cli_sync(&config, force),
        Command::Doctor => run_doctor(&config),
        Command::Search {
            query,
            topic,
            limit,
        } => run_cli_search(&config, &query, topic.as_deref(), limit),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("[{APP_NAME}] error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_cli_sync(config: &AppConfig, force: bool) -> BoostResult<()> {
    let report = run_sync(config, force)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn run_doctor(config: &AppConfig) -> BoostResult<()> {
    let state = load_state(&config.state_file_path()).unwrap_or_default();
    let proj = resolve_project(config, None).ok();
    let skills = discover_skills(config, proj.as_ref()).unwrap_or_default();
    let guidelines = discover_guidelines(config).unwrap_or_default();
    let live_chunks = if config.index_db_path().is_file() {
        IndexStore::open(&config.index_db_path())
            .and_then(|s| s.count_chunks(None))
            .unwrap_or(0)
    } else {
        0
    };

    let report = json!({
        "server": APP_NAME,
        "version": APP_VERSION,
        "os": std::env::consts::OS,
        "runtime_mode": config.runtime_mode,
        "mirror_target": config.mirror_target,
        "data_dir": config.data_dir,
        "docs_dir": config.docs_dir(),
        "docs_dir_ready": config.docs_dir().join("documentation.md").is_file(),
        "index_db": config.index_db_path(),
        "index_db_ready": config.index_db_path().is_file(),
        "indexed_chunks_live": live_chunks,
        "codex_home": config.codex_home,
        "guidelines_dir": config.guidelines_dir,
        "guidelines_count": guidelines.len(),
        "skills_count": skills.len(),
        "skill_names": skills.iter().map(|s| &s.name).collect::<Vec<_>>(),
        "sync_state": state,
        "active_project": proj
    });

    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn run_cli_search(
    config: &AppConfig,
    query: &str,
    topic: Option<&str>,
    limit: usize,
) -> BoostResult<()> {
    let store = IndexStore::open(&config.index_db_path())?;
    let hits = store.search(query, Some(UPSTREAM_INDEX_SCOPE), topic, limit)?;
    println!("{}", serde_json::to_string_pretty(&hits)?);
    Ok(())
}
