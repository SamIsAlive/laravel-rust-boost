# Maintenance Guide (Human & Automated Agents)

This codebase is structured so both humans and coding agents can update it safely with minimal blast radius.

## 1. Adding a New MCP Tool
1. Declare the tool name, description, and JSON Schema in `src/mcp/registry.rs` (`tool_definitions`).
2. Add the match arm and handler function in `src/mcp/tools.rs`.
3. Add unit tests for input validation/parsing and verify with `cargo test && cargo clippy --all-targets`.
4. Document the tool in `skills/laravel-rust-boost/SKILL.md` and `README.md`, then run `./install.sh`.

## 2. Changing Upstream Branch (e.g. `0.x` -> `1.x`)
- Override temporarily with `LARAVEL_RUST_BOOST_BRANCH=1.x`, or update `UPSTREAM_DEFAULT_BRANCH` in `src/constants.rs`.
- Run `laravel-rust-boost sync --force` and confirm `laravel-rust-boost doctor` shows the updated branch and commit SHAs.

## 3. Adding Extra Documentation Sources
- Extend `src/sync/pipeline.rs` to fetch the new corpus into a dedicated subdirectory and index it via `IndexStore::replace_scope("<new-scope>", &chunks)`.
- Because `doc_chunks` is partitioned by `source_scope`, new sources never overwrite the `upstream` scope.

## 4. Adjusting Poll Frequency or GitHub Auth
- Default poll interval is `1800s` (30 min) using conditional `If-None-Match` ETags (HTTP 304 does not count against GitHub's rate limit).
- Edit `Environment=LARAVEL_RUST_BOOST_POLL_SECS=...` (or add an optional `LARAVEL_RUST_BOOST_GITHUB_TOKEN` via systemd `EnvironmentFile=`) in `systemd/laravel-rust-boost-daemon.service`, then run:
  ```bash
  systemctl --user daemon-reload && systemctl --user restart laravel-rust-boost-daemon.service
  ```

## 5. Verifying Live MCP Protocol End-to-End
```bash
printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"smoke","version":"1.0"}}}\n{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}\n{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"boost_status","arguments":{}}}\n' \
  | laravel-rust-boost mcp
```
