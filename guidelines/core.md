# Core Laravel for Rust + Boost MCP Guidelines

- **Docs-first always:** Before writing or modifying any Laravel for Rust API (routing, `#[laravel::input]` validation/auth, `#[model]`/migrations, queues, workflows, mail, Reverb, Inertia, testing), call `search_docs` or `read_doc` on the `laravel-rust-boost` MCP server. Never guess APIs from Laravel PHP or raw Axum.
- **Load domain skills on demand:** Call `list_skills` / `get_skill` (or read `.agents/skills/<name>/SKILL.md`) for the matching domain: `writing-laravel-rust-apps`, `database-and-models`, `validation-and-input`, `auth-and-authorization`, `queues-and-workflows`, `testing-laravel-rust-apps`, `inertia-frontend`.
- **Inspect real state before editing:** Use `application_info`, `list_routes`, `list_commands`, and `database_schema` instead of assuming models, columns, routes, or enabled Cargo features.
- **Compile-time safety is your ally:** Always verify backend changes with `compiler_diagnostics` (`cargo check` / `cargo clippy --all-targets`) and `cargo test` inside the project's container before reporting completion.
- **Keep code idiomatic and lean:** Organize by cohesive resource/domain, keep model policies and factories co-located with their model, and avoid speculative abstraction layers.
