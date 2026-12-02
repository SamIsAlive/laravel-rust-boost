<p align="center">
  <img src="assets/banner.svg" alt="laravel-rust-boost — MCP Server & 24/7 Sync Daemon for Laravel for Rust" width="100%" />
</p>

<p align="center">
  <strong>Stop AI coding agents from guessing PHP APIs in your Laravel for Rust apps.</strong><br/>
  Single-binary pure-Rust MCP server with offline SQLite FTS5 docs, structured <code>cargo clippy</code> diagnostics, and an always-on 2.7&nbsp;MB sync daemon.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-Edition%202024-F74C00?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/MCP-2025--03--26-2ea043?style=flat-square" alt="MCP 2025-03-26" />
  <img src="https://img.shields.io/badge/OS-Linux%20%7C%20macOS%20%7C%20Windows-1f6feb?style=flat-square" alt="Cross-Platform" />
  <img src="https://img.shields.io/badge/Daemon%20RAM-~2.7%20MB-8957e5?style=flat-square" alt="2.7 MB RAM" />
  <img src="https://img.shields.io/badge/License-MIT-30363d?style=flat-square" alt="MIT License" />
</p>

<p align="center">
  <a href="#-30-second-install">Install</a> &nbsp;·&nbsp;
  <a href="#-connect-your-agent">Connect Agent</a> &nbsp;·&nbsp;
  <a href="#-13-mcp-tools--80-resources">13 MCP Tools</a> &nbsp;·&nbsp;
  <a href="#-how-it-works">Architecture</a> &nbsp;·&nbsp;
  <a href="MAINTENANCE.md">Maintenance</a>
</p>

---

## ⚡ Why Laravel Rust Boost?

**Laravel for Rust (`laravel-rust`)** ships fast-moving `0.x` APIs that no LLM has memorized yet. Without live tooling, agents hallucinate PHP Eloquent methods, invent raw Axum boilerplate, or miss compile-time authorization rules.

| Without Boost | With `laravel-rust-boost` |
| :--- | :--- |
| Agents guess Laravel PHP or stale Axum syntax | **`search_docs` + `read_doc`** query **1,316+ FTS5 BM25 chunks** offline — and prefer your project's exact `Cargo.lock` crate docs |
| Outdated docs after every `0.x` commit | **Always-on Rust daemon (~2.7 MB RAM)** polls GitHub via conditional `ETag` (`304` = zero rate-limit burn) & atomically reindexes in WAL mode |
| Blind edits without seeing compiler output | **`compiler_diagnostics`** runs `cargo check` / `cargo clippy --all-targets --message-format=json` right inside your Docker container or host |
| Fragile setup across OSes & AI clients | **One native binary** for Linux, macOS & Windows · auto-detects Docker Compose or native host · works in **Claude Code, Codex, Cursor, Windsurf & Antigravity** |

---

## 👀 See It in Action

```text
Agent → search_docs({ query: "#[laravel::input] validate", limit: 2 })
  ✓ 2 hits from 1,316 FTS5 chunks (laravel-rust v0.1.4) in 0.8ms
    1. validation.md  → Form Structs & Explicit Authorization
    2. requests.md    → Typed Input Extraction (Valid<T>)

Agent → compiler_diagnostics({ clippy: true })
  ✓ cargo clippy --all-targets --message-format=json (service: app)
    exit_code: 0 · 0 errors · 0 warnings

Agent → boost_status()
  ✓ daemon: active (ETag 304) · 68 guides · 8 skills · 3 guidelines · runtime: auto
```

---

## 🏗 How It Works

```mermaid
flowchart LR
    U["Upstream GitHub & crates.io<br/>laravel/rust · rust-framework"]
    D["24/7 Rust Daemon (~2.7 MB)<br/>ETag 304 · Atomic Swap"]
    I[("SQLite FTS5 (WAL)<br/>1,316+ BM25 Chunks")]
    M["laravel-rust-boost mcp<br/>13 Tools · 80+ Resources"]
    R["Auto Runtime<br/>Docker Compose or Native Host"]
    A["AI Coding Agents<br/>Claude Code · Codex · Cursor · Windsurf"]

    U -->|"conditional ETag"| D
    D -->|"zero-lock WAL rebuild"| I
    I <--> M
    R <--> M
    M <-->|"JSON-RPC 2.0 stdio"| A
```

---

## 🚀 30-Second Install

### Linux & macOS
```bash
git clone https://github.com/SamIsAlive/laravel-rust-boost.git
cd laravel-rust-boost
./install.sh
```
Builds the release binary to `~/.local/bin/laravel-rust-boost`, builds the initial FTS5 index, and enables the 24/7 background daemon (**`systemd --user`** on Linux, **`launchd`** on macOS).

### Windows (PowerShell)
```powershell
git clone https://github.com/SamIsAlive/laravel-rust-boost.git
cd laravel-rust-boost
.\install.ps1
```
Installs `laravel-rust-boost.exe` into `%LOCALAPPDATA%\laravel-rust-boost\bin`, updates your User `PATH`, runs the initial sync, and registers a hidden logon Scheduled Task (`LaravelRustBoostDaemon`).

### Or via Cargo
```bash
cargo install --path .
laravel-rust-boost sync
```

---

## 🔌 Connect Your Agent

### Claude Code
```bash
claude mcp add laravel-rust-boost -- laravel-rust-boost mcp
```

### OpenAI Codex (`~/.codex/config.toml`)
```toml
[mcp_servers.laravel-rust-boost]
command = "laravel-rust-boost"
args = ["mcp"]
startup_timeout_sec = 30.0
tool_timeout_sec = 180.0
```

### Cursor / Windsurf / Antigravity (MCP JSON)
```json
{
  "mcpServers": {
    "laravel-rust-boost": {
      "command": "laravel-rust-boost",
      "args": ["mcp"]
    }
  }
}
```

---

## 🛠 13 MCP Tools & 80+ Resources

| Category | Tools | What They Give Your Agent |
| :--- | :--- | :--- |
| **Version-Matched Docs** | `search_docs`, `read_doc`, `list_docs` | Instant BM25 search across all 68 official guides; `read_doc` automatically prefers the locked `laravel-rust` crate docs in your project container or host registry |
| **Skills & Guidelines** | `list_skills`, `get_skill`, `boost_status` | Serves the 7 official Laravel for Rust skills (project `.agents/skills/` overrides global), Boost guidelines, and live sync/version telemetry |
| **App & Compiler** | `application_info`, `list_routes`, `list_commands`, `compiler_diagnostics` | Inspects `Cargo.toml`/`Cargo.lock` features, routes, console commands, and structured `cargo check` / `cargo clippy --all-targets` diagnostics |
| **Database & Logs** | `database_schema`, `database_query`, `recent_logs` | Inspects `database/migrations/` + `src/models/`, runs **strictly read-only SQL** (`SELECT`/`EXPLAIN`/`PRAGMA` only), and tails bounded Compose logs |

Also exposed as native **MCP Resources**: `laravel-rust://docs/<file>`, `laravel-rust://skills/<name>`, `laravel-rust://guidelines/<name>`, and `laravel-rust://status`.

---

## ⚙️ CLI, Configuration & Daemon Operations

<details>
<summary><strong>CLI commands & terminal quick-test</strong></summary>

```bash
laravel-rust-boost mcp                         # Start MCP JSON-RPC 2.0 stdio server
laravel-rust-boost daemon --poll-secs 1800     # Start continuous background sync loop
laravel-rust-boost sync [--force]              # Run one-shot upstream sync + FTS5 reindex
laravel-rust-boost doctor                      # Print JSON health, index & project diagnostics
laravel-rust-boost search "durable workflows"  # Test BM25 search directly from terminal
```

</details>

<details>
<summary><strong>Environment variables & per-project <code>.env.mcp</code></strong></summary>

| Variable | Default | Description |
| :--- | :--- | :--- |
| `LARAVEL_RUST_BOOST_RUNTIME` | `auto` | `auto` (Docker if container running, else host), `docker` (strict container-only), or `host` |
| `LARAVEL_RUST_BOOST_MIRROR` | `auto` | `auto` (mirror only to existing `~/.codex`/`~/.claude`), `codex`, `claude`, or `none` |
| `LARAVEL_RUST_BOOST_POLL_SECS` | `1800` | Background poll interval in seconds (min `60`; conditional ETag 304 avoids rate limits) |
| `LARAVEL_RUST_BOOST_BRANCH` | `0.x` | Upstream Laravel for Rust branch to track |
| `LARAVEL_RUST_BOOST_DATA_DIR` | OS default | Data/index directory (`~/.local/share/laravel-rust-boost` or `%LOCALAPPDATA%\laravel-rust-boost`) |
| `LARAVEL_RUST_BOOST_GITHUB_TOKEN` | *(none)* | Optional GitHub token for higher API limits |
| `LARAVEL_RUST_BOOST_PROJECT` | *(auto)* | Explicit project root override |

Per-project `.env.mcp` overrides: `MCP_SERVICE`, `MCP_COMPOSE_FILE`, `MCP_WORKDIR`, `MCP_DB_SERVICE`.

</details>

<details>
<summary><strong>Checking the background daemon (Linux / macOS / Windows)</strong></summary>

- **Linux (`systemd --user`):**
  ```bash
  systemctl --user status laravel-rust-boost-daemon.service
  journalctl --user -u laravel-rust-boost-daemon.service -n 30 --no-pager
  ```
- **macOS (`launchd`):**
  ```bash
  launchctl list | grep laravel-rust-boost
  tail -n 30 ~/.local/share/laravel-rust-boost/logs/daemon.err.log
  ```
- **Windows (Task Scheduler):**
  ```powershell
  Get-ScheduledTask -TaskName LaravelRustBoostDaemon | Get-ScheduledTaskInfo
  ```

</details>

---

## 📚 Project Docs & License

- [ARCHITECTURE.md](ARCHITECTURE.md) — Full module map and dataflow
- [MAINTENANCE.md](MAINTENANCE.md) — Guide for adding tools, tracking `1.x`, and live MCP smoke tests
- [PROJECT_SPEC.md](PROJECT_SPEC.md) — Contracts, configuration keys, and limits

> *Disclaimer: `laravel-rust-boost` is an unofficial community project inspired by [Laravel Boost](https://github.com/laravel/boost) and built for [Laravel for Rust](https://github.com/laravel/rust). Not affiliated with or endorsed by Laravel LLC.*

Released under the [MIT License](LICENSE).
