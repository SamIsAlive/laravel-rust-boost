//! Cross-platform native host runtime (Linux, macOS, and Windows).
//!
//! Avoids POSIX shell (`sh`) and Python dependencies completely by invoking
//! `cargo`, `laravel`, and `rustc` directly and parsing `cargo metadata` JSON
//! in pure Rust.

use crate::constants::{MAX_DOC_READ_BYTES, UPSTREAM_CRATE_NAME};
use crate::docker::compose::CommandOutput;
use crate::error::{BoostError, BoostResult};
use crate::types::ProjectContext;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Resolve the `docs/` directory bundled inside the locked `laravel-rust` crate
/// directly via `cargo metadata` (works identically on Linux, macOS, and Windows).
pub fn resolve_host_crate_docs_dir(project: &ProjectContext) -> BoostResult<PathBuf> {
    let out = run_cargo_metadata(&project.project_root)?;
    if !out.status.success() {
        return Err(BoostError::Project(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }

    let meta: Value = serde_json::from_slice(&out.stdout)?;
    let packages = meta
        .get("packages")
        .and_then(Value::as_array)
        .ok_or_else(|| BoostError::Project("cargo metadata missing 'packages' array".into()))?;

    for pkg in packages {
        if pkg.get("name").and_then(Value::as_str) == Some(UPSTREAM_CRATE_NAME)
            && let Some(manifest_str) = pkg.get("manifest_path").and_then(Value::as_str)
        {
            let docs_dir = PathBuf::from(manifest_str)
                .parent()
                .map(|p| p.join("docs"))
                .ok_or_else(|| {
                    BoostError::Project("invalid manifest_path in cargo metadata".into())
                })?;
            if docs_dir.is_dir() {
                return Ok(docs_dir);
            }
        }
    }

    Err(BoostError::NotFound(format!(
        "crate '{UPSTREAM_CRATE_NAME}' docs directory not found via cargo metadata"
    )))
}

/// Read a single Markdown guide from the host's Cargo registry crate docs.
pub fn read_host_crate_doc(project: &ProjectContext, file_name: &str) -> BoostResult<String> {
    if file_name.contains('/') || file_name.contains('\\') || file_name.contains("..") {
        return Err(BoostError::InvalidInput(format!(
            "invalid doc filename: '{file_name}'"
        )));
    }
    let docs_dir = resolve_host_crate_docs_dir(project)?;
    let path = docs_dir.join(file_name);
    if !path.is_file() {
        return Err(BoostError::NotFound(format!(
            "doc '{file_name}' not found in host crate docs ({})",
            docs_dir.display()
        )));
    }
    let raw = fs::read_to_string(path)?;
    Ok(truncate_utf8(&raw, MAX_DOC_READ_BYTES))
}

/// Execute a Laravel for Rust console command natively on the host (`laravel <args>`,
/// falling back to `cargo run --quiet -- <args>`).
pub fn run_host_laravel_command(
    project: &ProjectContext,
    subcommand: &str,
) -> BoostResult<CommandOutput> {
    let args: Vec<&str> = subcommand.split_whitespace().collect();
    if let Ok(out) = Command::new("laravel")
        .current_dir(&project.project_root)
        .args(&args)
        .output()
    {
        return Ok(format_host_output(out));
    }

    let mut cargo_args = vec!["run", "--quiet", "--"];
    cargo_args.extend(args);
    let out = Command::new("cargo")
        .current_dir(&project.project_root)
        .args(&cargo_args)
        .output()
        .map_err(|e| BoostError::Project(format!("failed running host cargo command: {e}")))?;

    Ok(format_host_output(out))
}

/// Run `cargo check` or `cargo clippy --all-targets` in JSON mode on the host.
pub fn run_host_compiler_diagnostics(
    project: &ProjectContext,
    use_clippy: bool,
) -> BoostResult<CommandOutput> {
    let args: &[&str] = if use_clippy {
        &["clippy", "--all-targets", "--message-format=json"]
    } else {
        &["check", "--all-targets", "--message-format=json"]
    };
    let out = Command::new("cargo")
        .current_dir(&project.project_root)
        .args(args)
        .output()
        .map_err(|e| BoostError::Project(format!("failed running host cargo diagnostics: {e}")))?;
    Ok(format_host_output(out))
}

/// Query host `rustc --version`.
pub fn host_rustc_version(project: &ProjectContext) -> Option<String> {
    let out = Command::new("rustc")
        .current_dir(&project.project_root)
        .arg("--version")
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        None
    }
}

fn run_cargo_metadata(project_root: &Path) -> BoostResult<Output> {
    let offline = Command::new("cargo")
        .current_dir(project_root)
        .args(["metadata", "--format-version", "1", "--offline"])
        .output();
    if let Ok(out) = offline
        && out.status.success()
    {
        return Ok(out);
    }

    Command::new("cargo")
        .current_dir(project_root)
        .args(["metadata", "--format-version", "1"])
        .output()
        .map_err(|e| BoostError::Project(format!("failed running cargo metadata: {e}")))
}

fn format_host_output(out: Output) -> CommandOutput {
    CommandOutput {
        service: "host".to_string(),
        exit_code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn truncate_utf8(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_string();
    }
    let mut end = max_bytes;
    while !input.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n\n[truncated at {} bytes]", &input[..end], end)
}
