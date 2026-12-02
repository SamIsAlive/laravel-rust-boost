# Laravel for Rust Beta (`0.x`) Safety Guidelines

- `laravel-rust` is currently in public beta (`0.x`); minor releases can introduce breaking changes to macros, traits, or config keys.
- Always pin `laravel-rust` and the Rust toolchain (1.99+) with a committed `Cargo.lock`. Never run blind `cargo update`.
- Check `boost_status` to compare the project's locked `laravel-rust` version in `Cargo.lock` against the latest synced upstream commit and crates.io release.
- When upgrading `laravel-rust` intentionally, update `Cargo.lock` inside the container, re-verify with `cargo clippy --all-targets` and `cargo test`, and refresh `.agents/skills/` from upstream.
