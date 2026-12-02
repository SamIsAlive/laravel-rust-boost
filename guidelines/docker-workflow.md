# Docker & Container-First Workflow Guidelines

- Run Cargo, `laravel` CLI commands, tests, and database tools inside the project's Docker Compose containers—never fall back silently to host Rust/Cargo or another running project's container.
- Inside an initialized project with `Cargo.lock`, `read_doc` automatically prefers the exact crate-bundled documentation inside the `app` container (`docs-path.sh`), falling back to the daemon-synced corpus only when no container is running or before scaffolding.
- Configure persistent named Docker volumes for Cargo's registry/git cache and shared `CARGO_BUILD_BUILD_DIR` so container builds stay fast across restarts.
- Keep database queries strictly read-only when inspecting via `database_query`, and never run destructive migrations or reset volumes without explicit user authorization.
