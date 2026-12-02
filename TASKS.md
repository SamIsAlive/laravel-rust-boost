# Tasks — Laravel Rust Boost

- [x] Scaffold modular Rust crate (`constants`, `config`, `error`, `types`, `storage`)
- [x] Implement heading-aware Markdown chunker and WAL-mode SQLite FTS5 BM25 index
- [x] Implement ETag/SHA-aware upstream sync pipeline (`laravel/rust` skills + `laravel/rust-framework` docs + crates.io version + `$CODEX_HOME` mirror)
- [x] Implement strict project detector (CLI / Codex slot / cwd, Cargo.toml, Cargo.lock, `.env.mcp`) and Docker Compose bridge
- [x] Implement JSON-RPC 2.0 MCP stdio server (13 tools + MCP resources)
- [x] Implement continuous Rust background daemon + `systemd --user` service unit + `install.sh`
- [x] Author modular guidelines (`guidelines/*.md`), `laravel-rust-boost` skill, `ARCHITECTURE.md`, `MAINTENANCE.md`, and `README.md`
- [x] Run `cargo test` and `cargo clippy --all-targets`
- [x] Run `./install.sh`, verify `laravel-rust-boost-daemon.service` is active, wire Codex MCP (`~/.codex/config.toml` + `AGENTS.md`), and verify live MCP stdio handshake + tool calls
- [x] Add cross-platform support (Linux, macOS, Windows): `#[cfg(unix)]` perms, `USERPROFILE`/`LOCALAPPDATA`, pure-Rust host runtime (`cargo metadata`), `LARAVEL_RUST_BOOST_RUNTIME` & `LARAVEL_RUST_BOOST_MIRROR`
- [x] Add open-source release polish: `LICENSE`, `.gitignore`, `install.ps1`, macOS `launchd` in `install.sh`, GitHub Actions CI & Release workflows, multi-client `README.md`
- [x] Re-verify `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, reinstall binary & restart local daemon, and confirm live MCP handshake
