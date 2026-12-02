//! Unified runtime dispatcher selecting Docker Compose or native Host execution
//! based on `AppConfig.runtime_mode` (`auto` | `docker` | `host`).

pub mod host;

use crate::config::{AppConfig, RuntimeMode};
use crate::docker::compose::{
    CommandOutput, exec_in_service, read_container_doc, resolve_app_service,
    run_compiler_diagnostics as run_docker_compiler_diagnostics,
    run_laravel_command as run_docker_laravel_command,
};
use crate::error::BoostResult;
use crate::runtime::host::{
    host_rustc_version, read_host_crate_doc, run_host_compiler_diagnostics,
    run_host_laravel_command,
};
use crate::types::ProjectContext;

/// Determine whether Docker Compose should handle commands for this project.
pub fn should_use_docker(config: &AppConfig, project: &ProjectContext) -> bool {
    match config.runtime_mode {
        RuntimeMode::Docker => true,
        RuntimeMode::Host => false,
        RuntimeMode::Auto => {
            if project.compose_file.is_none() {
                return false;
            }
            // In Auto mode, prefer Docker only when the resolved app container responds cleanly.
            resolve_app_service(project)
                .ok()
                .and_then(|svc| exec_in_service(project, &svc, &["true"]).ok())
                .map(|out| out.exit_code == 0)
                .unwrap_or(false)
        }
    }
}

/// Read a crate-bundled documentation guide from the active project runtime
/// (Docker container or native host Cargo registry).
pub fn read_project_crate_doc(
    config: &AppConfig,
    project: &ProjectContext,
    file_name: &str,
) -> BoostResult<(&'static str, String)> {
    if should_use_docker(config, project) {
        let text = read_container_doc(project, file_name)?;
        Ok(("project-container-crate", text))
    } else {
        let text = read_host_crate_doc(project, file_name)?;
        Ok(("project-host-crate", text))
    }
}

/// Run a Laravel for Rust console subcommand (`route:list`, `list`, etc.).
pub fn run_laravel_command(
    config: &AppConfig,
    project: &ProjectContext,
    subcommand: &str,
) -> BoostResult<CommandOutput> {
    if should_use_docker(config, project) {
        run_docker_laravel_command(project, subcommand)
    } else {
        run_host_laravel_command(project, subcommand)
    }
}

/// Run `cargo check` or `cargo clippy --all-targets` in JSON diagnostic mode.
pub fn run_compiler_diagnostics(
    config: &AppConfig,
    project: &ProjectContext,
    use_clippy: bool,
) -> BoostResult<CommandOutput> {
    if should_use_docker(config, project) {
        run_docker_compiler_diagnostics(project, use_clippy)
    } else {
        run_host_compiler_diagnostics(project, use_clippy)
    }
}

/// Query active `rustc --version` (container or host).
pub fn detect_rustc_version(config: &AppConfig, project: &ProjectContext) -> Option<String> {
    if should_use_docker(config, project) {
        resolve_app_service(project)
            .ok()
            .and_then(|svc| exec_in_service(project, &svc, &["rustc", "--version"]).ok())
            .filter(|out| out.exit_code == 0)
            .map(|out| out.stdout.trim().to_string())
    } else {
        host_rustc_version(project)
    }
}
