# Architecture — `laravel-rust-boost`

```mermaid
flowchart TB
    subgraph UPSTREAM["Upstream Sources"]
        U1["github.com/laravel/rust (0.x/.agents/skills)"]
        U2["github.com/laravel/rust-framework (0.x/docs)"]
        U3["crates.io/api/v1/crates/laravel-rust"]
    end

    subgraph DAEMON["Background Rust Daemon (systemd --user)"]
        D1["sync/github.rs<br/>ETag / Commit SHA probe"]
        D2["sync/pipeline.rs<br/>Atomic stage & swap"]
        D3["indexer/markdown.rs + store.rs<br/>Heading chunker + SQLite FTS5 (WAL)"]
    end

    subgraph STATE["Shared Local State (~/.local/share/laravel-rust-boost)"]
        S1["docs/*.md + SYNC_METADATA.txt"]
        S2["skills/* + guidelines/*.md"]
        S3["index.sqlite (FTS5 BM25)"]
        S4["sync-state.json"]
    end

    subgraph MIRROR["Codex Global Mirror (~/.codex)"]
        M1["skills/* (7 official + laravel-rust-boost)"]
        M2["references/laravel-rust-docs/*.md"]
    end

    subgraph MCP["MCP Stdio Server (Codex per-thread process)"]
        P1["mcp/server.rs + registry.rs + tools.rs"]
        P2["project/detect.rs<br/>CLI -> Codex slot -> cwd -> Cargo.lock"]
        P3["docker/compose.rs<br/>Scoped docker compose exec -T"]
    end

    U1 & U2 & U3 --> D1 --> D2
    D2 --> S1 & S2 & S4
    D2 --> M1 & M2
    D2 --> D3 --> S3
    P1 --> S3 & S1 & S2 & S4
    P1 --> P2 --> P3
```

## Design Principles
1. **Single source of truth for constants:** Every URL, path convention, env var, limit, and SQL guard lives in `src/constants.rs`.
2. **Zero lock contention between daemon & MCP:** SQLite runs in WAL mode with `busy_timeout`, state files use atomic temp-write + rename, and directories swap atomically from `.stage-*`.
3. **Strict stdout/stderr separation:** MCP `stdout` carries only newline-delimited JSON-RPC 2.0 frames; all daemon and debug logs go strictly to `stderr`.
4. **Fail-closed project isolation:** Never guesses unrelated running Docker containers; honors CLI `--project`, Codex slot metadata, `.env.mcp`, and process `cwd`.
