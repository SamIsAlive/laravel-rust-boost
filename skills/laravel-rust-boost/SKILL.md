---
name: laravel-rust-boost
description: Uses the local laravel-rust-boost MCP server (BM25 docs search, project/container introspection, compiler diagnostics, read-only DB inspection, and skills/guidelines) to build and verify Laravel for Rust applications accurately. Use whenever working on a Laravel for Rust project or bootstrapping a new Laravel for Rust backend.
---

# Using Laravel Rust Boost MCP

The `laravel-rust-boost` MCP server provides Boost-parity tooling for Laravel for Rust (`laravel-rust`), backed by an always-on Rust daemon that syncs official upstream documentation and skills into a local SQLite FTS5 index.

## Required Workflow

1. **Discover project state first:**
   - Call `application_info` to confirm the locked `laravel-rust` version, enabled Cargo features (`database-postgres`, `inertia`, `reverb`, etc.), routes, models, and Compose topology.
   - Call `boost_status` when checking sync freshness or comparing your locked version with upstream.

2. **Consult version-matched documentation before coding:**
   - Call `search_docs(query, topic?)` to find exact macros, traits, extractors, and signatures.
   - Call `read_doc(file, section?)` to read full guides (`routing.md`, `models.md`, `validation.md`, `workflows.md`, `testing.md`, etc.). When a project container is running, `read_doc` prefers the crate's exact bundled Markdown docs inside the container.
   - Never guess APIs from Laravel PHP or raw Axum.

3. **Load specialized domain skills:**
   - Call `list_skills` and `get_skill(name)` (or read `.agents/skills/<name>/SKILL.md`) for:
     - `writing-laravel-rust-apps`
     - `database-and-models`
     - `validation-and-input`
     - `auth-and-authorization`
     - `queues-and-workflows`
     - `testing-laravel-rust-apps`
     - `inertia-frontend`

4. **Inspect runtime & verify with the compiler:**
   - Use `list_routes`, `list_commands`, `database_schema`, `database_query` (strictly read-only SQL), and `recent_logs` for live containerized app introspection.
   - Before finishing any backend change, run `compiler_diagnostics(clippy: true)` and `cargo test` inside the project's container.
