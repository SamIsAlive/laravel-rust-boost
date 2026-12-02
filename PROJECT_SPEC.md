# Laravel Rust Boost (`laravel-rust-boost`)

## Purpose
Standalone, modular Rust MCP server and always-on background sync daemon bringing **Laravel Boost parity** to **Laravel for Rust** (`laravel-rust`) projects in Codex.

## Architecture & Module Map
- `src/constants.rs`: Single source of truth for all constants, env var names, `.env.mcp` keys, upstream GitHub/crates.io endpoints, poll/backoff bounds, and SQL safety policies.
- `src/config.rs`: Typed `AppConfig` resolved from environment variables and CLI flags (no global mutable state).
- `src/error.rs`: Typed `BoostError` hierarchy preserving root causes across I/O, HTTP, SQLite, Docker, and MCP layers.
- `src/types.rs`: Serializable domain DTOs (`SyncState`, `SyncReport`, `DocChunk`, `SearchHit`, `ProjectContext`, `SkillDescriptor`, `GuidelineDescriptor`).
- `src/storage/state.rs`: Atomic write-temp-rename JSON state persistence (`sync-state.json`).
- `src/indexer/`: Heading-aware Markdown chunker (`markdown.rs`) and WAL-mode SQLite FTS5 BM25 index (`store.rs`).
- `src/sync/`: Conditional ETag/SHA GitHub & crates.io client (`github.rs`) and atomic sync + reindex + `$CODEX_HOME` mirror pipeline (`pipeline.rs`).
- `src/project/`: Strict project boundary resolver (`detect.rs`, CLI → Codex slot metadata → cwd, `Cargo.toml`/`Cargo.lock`/`.env.mcp`) and skills/guidelines loader (`skills.rs`).
- `src/runtime/`: Unified execution dispatcher (`mod.rs`, `host.rs`) supporting `auto`, `docker`, and `host` modes across Linux, macOS, and Windows (pure-Rust `cargo metadata` crate-doc lookup, zero `sh`/`python3` requirement on host).
- `src/docker/compose.rs`: Scoped `docker compose exec -T` runner for container crate docs (`docs-path.sh`), `laravel` CLI, `cargo check`/`clippy --message-format=json`, bounded logs, and strictly read-only SQL execution.
- `src/daemon/runner.rs`: Graceful SIGINT/SIGTERM continuous Rust daemon with bounded exponential backoff.
- `src/mcp/`: JSON-RPC 2.0 stdio server (`protocol.rs`, `registry.rs`, `tools.rs`, `server.rs`) exposing 13 tools and native MCP resources (`laravel-rust://docs/*`, `skills/*`, `guidelines/*`, `status`).

## Interfaces & Configuration Keys
- **CLI subcommands:** `mcp`, `daemon [--poll-secs N] [--force-initial]`, `sync [--force]`, `doctor`, `search <query> [--topic FILE] [--limit N]`.
- **Environment variables:** `LARAVEL_RUST_BOOST_DATA_DIR`, `CODEX_HOME`, `CLAUDE_HOME`, `LARAVEL_RUST_BOOST_BRANCH` (default `0.x`), `LARAVEL_RUST_BOOST_POLL_SECS` (default `1800`, min `60`), `LARAVEL_RUST_BOOST_MAX_BACKOFF_SECS` (default `3600`), `LARAVEL_RUST_BOOST_GITHUB_TOKEN` (optional), `LARAVEL_RUST_BOOST_PROJECT`, `LARAVEL_RUST_BOOST_RUNTIME` (`auto`|`docker`|`host`), `LARAVEL_RUST_BOOST_MIRROR` (`auto`|`codex`|`claude`|`none`), `LARAVEL_RUST_BOOST_DEBUG`.
- **Installers & CI:** `install.sh` (Linux `systemd --user` + macOS `launchd`), `install.ps1` (Windows Task Scheduler + User PATH), `.github/workflows/ci.yml` (Linux/macOS/Windows matrix), `.github/workflows/release.yml` (prebuilt cross-platform release archives).
- **Per-project `.env.mcp` keys:** `MCP_SERVICE`, `MCP_COMPOSE_FILE`, `MCP_WORKDIR`, `MCP_DB_SERVICE`.
- **Data directory:** `~/.local/share/laravel-rust-boost/` (`docs/`, `skills/`, `guidelines/`, `index.sqlite`, `sync-state.json`).
- **Codex integration:** Registered in `~/.codex/config.toml` under `[mcp_servers.laravel-rust-boost]`; daemon managed by `~/.config/systemd/user/laravel-rust-boost-daemon.service`.

## Build, Test & Run Commands
- `cargo test` — unit & integration tests (chunker, FTS5 search, Cargo parsing, SQL read-only policy, backoff)
- `cargo clippy --all-targets` — lint verification
- `./install.sh` — release build, install `~/.local/bin/laravel-rust-boost`, initial sync, enable & start systemd user daemon
- `laravel-rust-boost doctor` — inspect sync state, FTS5 index health, skills, guidelines, and project context

## Limitations
- `laravel-rust` is currently in beta (`0.x`); upstream directory layouts or CLI output formats may evolve before `1.0`.
- Container introspection tools (`list_routes`, `list_commands`, `compiler_diagnostics`, `database_query`, `recent_logs`) require the target project's Docker Compose stack to be running; docs/skills/static schema tools work offline regardless.
- `search_docs` queries the continuously synced local FTS5 index; `read_doc` prefers exact container crate docs (`docs-path.sh`) when a running project container is present.
