//! Implementation of all MCP Boost tools.

use crate::config::AppConfig;
use crate::constants::{
    APP_NAME, APP_VERSION, DEFAULT_LOG_LINES, DEFAULT_SEARCH_LIMIT, MAX_DOC_READ_BYTES,
    PROJECT_MIGRATIONS_DIR, PROJECT_MODELS_DIR, PROJECT_ROUTES_DIR,
};
use crate::docker::compose::{list_compose_services, read_recent_logs, run_readonly_sql};
use crate::error::{BoostError, BoostResult};
use crate::indexer::store::IndexStore;
use crate::mcp::protocol::{tool_json_result, tool_text_result};
use crate::project::detect::{list_migration_files, list_rs_files, resolve_project};
use crate::project::skills::{discover_guidelines, discover_skills, read_guideline, read_skill};
use crate::runtime::{
    detect_rustc_version, read_project_crate_doc, run_compiler_diagnostics, run_laravel_command,
    should_use_docker,
};
use crate::storage::state::load_state;
use crate::sync::pipeline::UPSTREAM_INDEX_SCOPE;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

pub fn dispatch_tool(config: &AppConfig, name: &str, args: &Value) -> Value {
    let result = match name {
        "search_docs" => handle_search_docs(config, args),
        "read_doc" => handle_read_doc(config, args),
        "list_docs" => handle_list_docs(config),
        "application_info" => handle_application_info(config, args),
        "list_routes" => handle_list_routes(config, args),
        "list_commands" => handle_list_commands(config, args),
        "compiler_diagnostics" => handle_compiler_diagnostics(config, args),
        "database_schema" => handle_database_schema(config, args),
        "database_query" => handle_database_query(config, args),
        "recent_logs" => handle_recent_logs(config, args),
        "list_skills" => handle_list_skills(config, args),
        "get_skill" => handle_get_skill(config, args),
        "boost_status" => handle_boost_status(config, args),
        other => Err(BoostError::NotFound(format!("unknown tool '{other}'"))),
    };

    match result {
        Ok(v) => v,
        Err(e) => tool_text_result(format!("Error in `{name}`: {e}"), true),
    }
}

fn optional_project_path(args: &Value) -> Option<PathBuf> {
    args.get("project_path")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
}

fn handle_search_docs(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let query = args.get("query").and_then(Value::as_str).ok_or_else(|| {
        BoostError::InvalidInput("missing required string parameter 'query'".into())
    })?;
    let topic = args.get("topic").and_then(Value::as_str);
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .map(|n| n as usize)
        .unwrap_or(DEFAULT_SEARCH_LIMIT);

    let store = IndexStore::open(&config.index_db_path())?;
    let hits = store.search(query, Some(UPSTREAM_INDEX_SCOPE), topic, limit)?;
    let state = load_state(&config.state_file_path()).unwrap_or_default();

    Ok(tool_json_result(&json!({
        "query": query,
        "topic": topic,
        "hits_count": hits.len(),
        "corpus": {
            "branch": state.branch,
            "laravel_rust_framework_sha": state.rust_framework_sha,
            "latest_crate_version": state.latest_crate_version,
            "last_sync_utc": state.last_sync_utc,
        },
        "hits": hits
    })))
}

fn handle_read_doc(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let raw_file = args.get("file").and_then(Value::as_str).ok_or_else(|| {
        BoostError::InvalidInput("missing required string parameter 'file'".into())
    })?;
    let section = args.get("section").and_then(Value::as_str);

    let file_name = normalize_doc_filename(raw_file)?;
    let proj_override = optional_project_path(args);

    // Prefer active project's crate-bundled docs (Docker container or host Cargo registry).
    let (source, content) = if let Ok(proj) = resolve_project(config, proj_override.as_deref()) {
        if proj.has_laravel_rust_dep {
            match read_project_crate_doc(config, &proj, &file_name) {
                Ok((src, text)) => (src.to_string(), text),
                Err(_) => (
                    "synced-upstream-corpus".to_string(),
                    read_local_doc(config, &file_name)?,
                ),
            }
        } else {
            (
                "synced-upstream-corpus".to_string(),
                read_local_doc(config, &file_name)?,
            )
        }
    } else {
        (
            "synced-upstream-corpus".to_string(),
            read_local_doc(config, &file_name)?,
        )
    };

    let filtered = match section {
        Some(sec) if !sec.trim().is_empty() => extract_matching_sections(&content, sec),
        _ => content,
    };

    Ok(tool_text_result(
        format!("<!-- source: {source} | file: {file_name} -->\n\n{filtered}"),
        false,
    ))
}

fn handle_list_docs(config: &AppConfig) -> BoostResult<Value> {
    let store = IndexStore::open(&config.index_db_path())?;
    let docs = store.list_docs(Some(UPSTREAM_INDEX_SCOPE))?;
    Ok(tool_json_result(&json!({
        "count": docs.len(),
        "docs": docs
    })))
}

fn handle_application_info(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let proj_override = optional_project_path(args);
    let proj = resolve_project(config, proj_override.as_deref())?;

    let models = list_rs_files(&proj.project_root.join(PROJECT_MODELS_DIR));
    let routes = list_rs_files(&proj.project_root.join(PROJECT_ROUTES_DIR));
    let migrations = list_migration_files(&proj.project_root.join(PROJECT_MIGRATIONS_DIR));
    let compose_services = list_compose_services(&proj).ok();
    let active_runtime = if should_use_docker(config, &proj) {
        "docker"
    } else {
        "host"
    };
    let rustc_version = detect_rustc_version(config, &proj);

    Ok(tool_json_result(&json!({
        "project": proj,
        "runtime_mode": config.runtime_mode,
        "effective_runtime": active_runtime,
        "models": models,
        "route_files": routes,
        "migrations_count": migrations.len(),
        "migrations": migrations,
        "compose_services": compose_services,
        "rustc_version": rustc_version,
    })))
}

fn handle_list_routes(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let proj_override = optional_project_path(args);
    let proj = resolve_project(config, proj_override.as_deref())?;

    if proj.has_laravel_rust_dep {
        match run_laravel_command(config, &proj, "route:list") {
            Ok(out) if out.exit_code == 0 => {
                return Ok(tool_json_result(&json!({
                    "source": "laravel-route-list",
                    "service": out.service,
                    "output": out.stdout
                })));
            }
            Ok(out) => {
                let route_files = list_rs_files(&proj.project_root.join(PROJECT_ROUTES_DIR));
                return Ok(tool_json_result(&json!({
                    "source": "command-failed-fallback-files",
                    "service": out.service,
                    "exit_code": out.exit_code,
                    "stderr": out.stderr,
                    "route_files": route_files
                })));
            }
            Err(_) => {}
        }
    }

    let route_files = list_rs_files(&proj.project_root.join(PROJECT_ROUTES_DIR));
    Ok(tool_json_result(&json!({
        "source": "static-route-files",
        "project_root": proj.project_root,
        "route_files": route_files
    })))
}

fn handle_list_commands(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let proj_override = optional_project_path(args);
    let proj = resolve_project(config, proj_override.as_deref())?;
    let out = run_laravel_command(config, &proj, "list")?;
    Ok(tool_json_result(&out))
}

fn handle_compiler_diagnostics(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let proj_override = optional_project_path(args);
    let use_clippy = args.get("clippy").and_then(Value::as_bool).unwrap_or(false);
    let proj = resolve_project(config, proj_override.as_deref())?;
    let out = run_compiler_diagnostics(config, &proj, use_clippy)?;

    let mut diagnostics = Vec::new();
    for line in out.stdout.lines() {
        if let Ok(val) = serde_json::from_str::<Value>(line)
            && val.get("reason").and_then(Value::as_str) == Some("compiler-message")
            && let Some(msg) = val.get("message")
        {
            let level = msg.get("level").and_then(Value::as_str).unwrap_or("info");
            let rendered = msg.get("rendered").and_then(Value::as_str).unwrap_or("");
            let code = msg
                .get("code")
                .and_then(|c| c.get("code"))
                .and_then(Value::as_str);
            diagnostics.push(json!({
                "level": level,
                "code": code,
                "rendered": rendered
            }));
        }
    }

    Ok(tool_json_result(&json!({
        "tool": if use_clippy { "cargo clippy --all-targets" } else { "cargo check --all-targets" },
        "service": out.service,
        "exit_code": out.exit_code,
        "diagnostics_count": diagnostics.len(),
        "diagnostics": diagnostics,
        "stderr": if diagnostics.is_empty() { out.stderr } else { String::new() }
    })))
}

fn handle_database_schema(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let proj_override = optional_project_path(args);
    let include_contents = args
        .get("include_migration_contents")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let proj = resolve_project(config, proj_override.as_deref())?;

    let mig_dir = proj.project_root.join(PROJECT_MIGRATIONS_DIR);
    let migration_files = list_migration_files(&mig_dir);
    let models = list_rs_files(&proj.project_root.join(PROJECT_MODELS_DIR));

    let mut migration_entries = Vec::new();
    for file in &migration_files {
        let mut entry = json!({ "file": file });
        if include_contents && let Ok(body) = fs::read_to_string(mig_dir.join(file)) {
            let snippet: String = body.chars().take(4000).collect();
            entry["content"] = json!(snippet);
        }
        migration_entries.push(entry);
    }

    Ok(tool_json_result(&json!({
        "project_root": proj.project_root,
        "models": models,
        "migrations_count": migration_files.len(),
        "migrations": migration_entries
    })))
}

fn handle_database_query(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let sql = args.get("sql").and_then(Value::as_str).ok_or_else(|| {
        BoostError::InvalidInput("missing required string parameter 'sql'".into())
    })?;
    let proj_override = optional_project_path(args);
    let proj = resolve_project(config, proj_override.as_deref())?;
    let out = run_readonly_sql(&proj, sql)?;
    Ok(tool_json_result(&out))
}

fn handle_recent_logs(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let proj_override = optional_project_path(args);
    let service = args.get("service").and_then(Value::as_str);
    let lines = args
        .get("lines")
        .and_then(Value::as_u64)
        .map(|n| n as usize)
        .unwrap_or(DEFAULT_LOG_LINES);
    let proj = resolve_project(config, proj_override.as_deref())?;
    let out = read_recent_logs(&proj, service, lines)?;
    Ok(tool_json_result(&out))
}

fn handle_list_skills(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let proj_override = optional_project_path(args);
    let proj = resolve_project(config, proj_override.as_deref()).ok();
    let skills = discover_skills(config, proj.as_ref())?;
    let guidelines = discover_guidelines(config)?;
    Ok(tool_json_result(&json!({
        "skills": skills,
        "guidelines": guidelines
    })))
}

fn handle_get_skill(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let name = args.get("name").and_then(Value::as_str).ok_or_else(|| {
        BoostError::InvalidInput("missing required string parameter 'name'".into())
    })?;
    let kind = args.get("kind").and_then(Value::as_str).unwrap_or("skill");
    let proj_override = optional_project_path(args);
    let proj = resolve_project(config, proj_override.as_deref()).ok();

    if kind == "guideline" {
        let (desc, body) = read_guideline(config, name)?;
        Ok(tool_text_result(
            format!(
                "<!-- guideline: {} | path: {} -->\n\n{}",
                desc.name,
                desc.path.display(),
                body
            ),
            false,
        ))
    } else {
        let (desc, body) = read_skill(config, proj.as_ref(), name)?;
        Ok(tool_text_result(
            format!(
                "<!-- skill: {} | origin: {} | path: {} -->\n\n{}",
                desc.name,
                desc.origin,
                desc.path.display(),
                body
            ),
            false,
        ))
    }
}

fn handle_boost_status(config: &AppConfig, args: &Value) -> BoostResult<Value> {
    let proj_override = optional_project_path(args);
    let proj = resolve_project(config, proj_override.as_deref()).ok();
    let state = load_state(&config.state_file_path()).unwrap_or_default();
    let indexed_chunks = IndexStore::open(&config.index_db_path())
        .and_then(|s| s.count_chunks(None))
        .unwrap_or(0);

    Ok(tool_json_result(&json!({
        "server": APP_NAME,
        "version": APP_VERSION,
        "os": std::env::consts::OS,
        "runtime_mode": config.runtime_mode,
        "mirror_target": config.mirror_target,
        "data_dir": config.data_dir,
        "index_db": config.index_db_path(),
        "indexed_chunks_live": indexed_chunks,
        "sync_state": state,
        "active_project": proj
    })))
}

fn normalize_doc_filename(raw: &str) -> BoostResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err(BoostError::InvalidInput(format!(
            "invalid doc filename '{raw}'"
        )));
    }
    if trimmed.ends_with(".md") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{trimmed}.md"))
    }
}

fn read_local_doc(config: &AppConfig, file_name: &str) -> BoostResult<String> {
    let primary = config.docs_dir().join(file_name);
    let fallback = config.codex_docs_mirror_dir().join(file_name);
    let path = if primary.is_file() {
        primary
    } else if fallback.is_file() {
        fallback
    } else {
        return Err(BoostError::NotFound(format!(
            "documentation guide '{file_name}' not found; run `laravel-rust-boost sync` first"
        )));
    };
    let raw = fs::read_to_string(path)?;
    if raw.len() <= MAX_DOC_READ_BYTES {
        Ok(raw)
    } else {
        let mut end = MAX_DOC_READ_BYTES;
        while !raw.is_char_boundary(end) {
            end -= 1;
        }
        Ok(format!("{}\n\n[truncated at {} bytes]", &raw[..end], end))
    }
}

fn extract_matching_sections(markdown: &str, needle: &str) -> String {
    let lower_needle = needle.to_lowercase();
    let mut out = String::new();
    let mut capturing = false;
    let mut in_fence = false;

    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
        }
        if !in_fence && (trimmed.starts_with("## ") || trimmed.starts_with("### ")) {
            capturing = trimmed.to_lowercase().contains(&lower_needle);
        }
        if capturing {
            out.push_str(line);
            out.push('\n');
        }
    }

    if out.trim().is_empty() {
        format!("No section matching '{needle}' found. Returning full guide instead:\n\n{markdown}")
    } else {
        out
    }
}
