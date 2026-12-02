//! Strict project boundary resolution and Cargo/Compose introspection.
//!
//! Resolution precedence mirrors the local Codex MCP isolation contract:
//! 1. Explicit CLI `--project` or `LARAVEL_RUST_BOOST_PROJECT`
//! 2. Codex slot metadata (`project-root` / `target-path` beside `CODEX_HOME`)
//! 3. Process current working directory (`PWD`)
//!
//! Never expands silently to unrelated ancestor projects or random running containers.

use crate::config::AppConfig;
use crate::constants::{
    ENV_MCP_FILE, KEY_MCP_COMPOSE_FILE, KEY_MCP_DB_SERVICE, KEY_MCP_SERVICE, KEY_MCP_WORKDIR,
    PROJECT_AGENTS_SKILLS_DIR, UPSTREAM_CRATE_NAME,
};
use crate::error::{BoostError, BoostResult};
use crate::types::ProjectContext;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Resolve the active project context (if a directory is available).
pub fn resolve_project(
    config: &AppConfig,
    override_dir: Option<&Path>,
) -> BoostResult<ProjectContext> {
    let (root, source) = resolve_project_root(config, override_dir)?;
    inspect_project(&root, source)
}

/// Inspect a specific project root without mutating anything.
pub fn inspect_project(root: &Path, resolution_source: String) -> BoostResult<ProjectContext> {
    let canonical = root.canonicalize().map_err(|e| {
        BoostError::Project(format!(
            "cannot access project root '{}': {e}",
            root.display()
        ))
    })?;

    let env_mcp = parse_env_file(&canonical.join(ENV_MCP_FILE));
    let cargo_toml_path = canonical.join("Cargo.toml");
    let has_cargo_toml = cargo_toml_path.is_file();

    let (package_name, has_laravel_rust_dep, laravel_rust_spec, enabled_features) =
        if has_cargo_toml {
            parse_cargo_toml(&cargo_toml_path)
        } else {
            (None, false, None, Vec::new())
        };

    let laravel_rust_locked_version = parse_cargo_lock_version(&canonical.join("Cargo.lock"));
    let compose_file = resolve_compose_file(&canonical, &env_mcp);
    let app_service = env_mcp.get(KEY_MCP_SERVICE).cloned();
    let db_service = env_mcp.get(KEY_MCP_DB_SERVICE).cloned();
    let workdir = env_mcp.get(KEY_MCP_WORKDIR).cloned();

    let skills_candidate = canonical.join(PROJECT_AGENTS_SKILLS_DIR);
    let project_skills_dir = if skills_candidate.is_dir() {
        Some(skills_candidate)
    } else {
        None
    };

    Ok(ProjectContext {
        project_root: canonical,
        resolution_source,
        has_cargo_toml,
        has_laravel_rust_dep,
        package_name,
        laravel_rust_spec,
        laravel_rust_locked_version,
        enabled_features,
        compose_file,
        app_service,
        db_service,
        workdir,
        project_skills_dir,
    })
}

fn resolve_project_root(
    config: &AppConfig,
    override_dir: Option<&Path>,
) -> BoostResult<(PathBuf, String)> {
    if let Some(dir) = override_dir {
        return Ok((dir.to_path_buf(), "tool-argument".into()));
    }
    if let Some(dir) = &config.explicit_project {
        return Ok((dir.clone(), "cli-or-env".into()));
    }
    if let Some(slot_dir) = read_codex_slot_metadata(&config.codex_home) {
        return Ok((slot_dir, "codex-slot-metadata".into()));
    }
    let cwd =
        env::current_dir().map_err(|e| BoostError::Project(format!("failed reading cwd: {e}")))?;
    Ok((cwd, "process-cwd".into()))
}

fn read_codex_slot_metadata(codex_home: &Path) -> Option<PathBuf> {
    let slot_dir = codex_home.parent()?;
    for file_name in ["project-root", "target-path"] {
        let p = slot_dir.join(file_name);
        if p.is_file()
            && let Ok(raw) = fs::read_to_string(&p)
        {
            let cleaned = raw.trim().trim_matches('"').trim_matches('\'').trim();
            if !cleaned.is_empty() {
                let candidate = PathBuf::from(cleaned);
                if candidate.is_dir() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn parse_env_file(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(raw) = fs::read_to_string(path) else {
        return map;
    };
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
            if !val.is_empty() {
                map.insert(k.trim().to_string(), val);
            }
        }
    }
    map
}

fn resolve_compose_file(root: &Path, env_mcp: &HashMap<String, String>) -> Option<PathBuf> {
    if let Some(explicit) = env_mcp.get(KEY_MCP_COMPOSE_FILE) {
        let p = PathBuf::from(explicit);
        let full = if p.is_absolute() { p } else { root.join(p) };
        if full.is_file() {
            return Some(full);
        }
    }
    for name in [
        "docker-compose.yml",
        "docker-compose.yaml",
        "compose.yml",
        "compose.yaml",
    ] {
        let candidate = root.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn parse_cargo_toml(path: &Path) -> (Option<String>, bool, Option<String>, Vec<String>) {
    let Ok(raw) = fs::read_to_string(path) else {
        return (None, false, None, Vec::new());
    };
    let Ok(val) = raw.parse::<toml::Value>() else {
        return (None, false, None, Vec::new());
    };

    let package_name = val
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(|n| n.as_str())
        .map(ToOwned::to_owned);

    let dep = val
        .get("dependencies")
        .and_then(|d| d.get(UPSTREAM_CRATE_NAME));

    match dep {
        None => (package_name, false, None, Vec::new()),
        Some(toml::Value::String(ver)) => (package_name, true, Some(ver.clone()), Vec::new()),
        Some(toml::Value::Table(tbl)) => {
            let ver = tbl
                .get("version")
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned)
                .or_else(|| {
                    tbl.get("git")
                        .and_then(|v| v.as_str())
                        .map(|g| format!("git:{g}"))
                });
            let features = tbl
                .get("features")
                .and_then(|f| f.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(ToOwned::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            (package_name, true, ver, features)
        }
        Some(_) => (package_name, true, None, Vec::new()),
    }
}

fn parse_cargo_lock_version(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let val = raw.parse::<toml::Value>().ok()?;
    let packages = val.get("package")?.as_array()?;
    for pkg in packages {
        if pkg.get("name").and_then(|n| n.as_str()) == Some(UPSTREAM_CRATE_NAME) {
            return pkg
                .get("version")
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned);
        }
    }
    None
}

/// List Rust source filenames in a project subdirectory (e.g. `src/models`, `src/routes`).
pub fn list_rs_files(dir: &Path) -> Vec<String> {
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut files = Vec::new();
    collect_files_with_ext(dir, dir, "rs", &mut files);
    files.sort();
    files
}

/// List migration filenames under `database/migrations/`.
pub fn list_migration_files(dir: &Path) -> Vec<String> {
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut files: Vec<String> = fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    files.sort();
    files
}

fn collect_files_with_ext(base: &Path, current: &Path, ext: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_files_with_ext(base, &p, ext, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some(ext)
            && let Ok(rel) = p.strip_prefix(base)
        {
            out.push(rel.display().to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parses_laravel_rust_cargo_toml_and_lock() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join("Cargo.toml"),
            r#"
[package]
name = "demo-app"
version = "0.1.0"

[dependencies]
laravel-rust = { version = "0.1", features = ["database-postgres", "inertia", "reverb"] }
"#,
        )
        .unwrap();
        fs::write(
            dir.path().join("Cargo.lock"),
            r#"
[[package]]
name = "laravel-rust"
version = "0.1.4"
"#,
        )
        .unwrap();

        let ctx = inspect_project(dir.path(), "test".into()).unwrap();
        assert!(ctx.has_laravel_rust_dep);
        assert_eq!(ctx.package_name.as_deref(), Some("demo-app"));
        assert_eq!(ctx.laravel_rust_locked_version.as_deref(), Some("0.1.4"));
        assert_eq!(
            ctx.enabled_features,
            vec!["database-postgres", "inertia", "reverb"]
        );
    }
}
