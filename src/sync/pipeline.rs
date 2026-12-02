//! Modular upstream sync pipeline.
//!
//! Steps:
//! 1. Probe upstream commit SHAs (conditional ETag) and latest `laravel-rust` crate version.
//! 2. When changed (or forced / missing local cache), download `.agents/skills` from
//!    `laravel/rust` and `docs/*.md` from `laravel/rust-framework` into a staging directory.
//! 3. Atomically swap data directories and mirror skills + reference docs to `$CODEX_HOME`.
//! 4. Atomically rebuild the SQLite FTS5 `upstream` index scope.
//! 5. Persist `sync-state.json` and `SYNC_METADATA.txt`.

use crate::config::{AppConfig, MirrorTarget};
use crate::constants::{
    DOCS_METADATA_FILE, UPSTREAM_CRATE_NAME, UPSTREAM_RUST_APP_REPO, UPSTREAM_RUST_FRAMEWORK_REPO,
};
use crate::error::BoostResult;
use crate::indexer::markdown::chunk_directory;
use crate::indexer::store::IndexStore;
use crate::storage::state::{load_state, save_state};
use crate::sync::github::UpstreamClient;
use crate::types::{SyncReport, SyncState};
use chrono::Utc;
use std::fs;
use std::path::Path;

pub const UPSTREAM_INDEX_SCOPE: &str = "upstream";

pub fn run_sync(config: &AppConfig, force: bool) -> BoostResult<SyncReport> {
    fs::create_dir_all(&config.data_dir)?;
    let mut state = load_state(&config.state_file_path())?;
    state.branch = config.upstream_branch.clone();

    let client = UpstreamClient::new(config.github_token.clone());
    let now_utc = Utc::now().to_rfc3339();
    state.last_check_utc = Some(now_utc.clone());

    let app_probe = client.probe_commit(
        UPSTREAM_RUST_APP_REPO,
        &config.upstream_branch,
        state.rust_app_sha.as_deref(),
        state.rust_app_etag.as_deref(),
    )?;
    let fw_probe = client.probe_commit(
        UPSTREAM_RUST_FRAMEWORK_REPO,
        &config.upstream_branch,
        state.rust_framework_sha.as_deref(),
        state.rust_framework_etag.as_deref(),
    )?;

    let crate_version = client
        .fetch_latest_crate_version(UPSTREAM_CRATE_NAME)
        .ok()
        .or_else(|| state.latest_crate_version.clone());

    let local_docs_missing = !config.docs_dir().join("documentation.md").is_file();
    let local_index_missing = !config.index_db_path().is_file();
    let needs_skills_sync = force || app_probe.changed || !config.skills_cache_dir().is_dir();
    let needs_docs_sync = force || fw_probe.changed || local_docs_missing;
    let needs_reindex = force || needs_docs_sync || local_index_missing;

    let mut installed_skills = state.skills_installed.clone();
    if needs_skills_sync {
        config.log_debug("syncing upstream skills from laravel/rust");
        let stage_skills = config.data_dir.join(".stage-skills");
        if stage_skills.exists() {
            fs::remove_dir_all(&stage_skills)?;
        }
        client.download_subpath_from_tarball(
            UPSTREAM_RUST_APP_REPO,
            &config.upstream_branch,
            ".agents/skills",
            &stage_skills,
            false,
        )?;
        ensure_scripts_executable(&stage_skills)?;
        replace_dir(&stage_skills, &config.skills_cache_dir())?;
        installed_skills = list_skill_dir_names(&config.skills_cache_dir())?;
        mirror_skills_if_enabled(config)?;
    }

    let mut docs_count = state.docs_count;
    if needs_docs_sync {
        config.log_debug("syncing upstream docs from laravel/rust-framework");
        let stage_docs = config.data_dir.join(".stage-docs");
        if stage_docs.exists() {
            fs::remove_dir_all(&stage_docs)?;
        }
        docs_count = client.download_subpath_from_tarball(
            UPSTREAM_RUST_FRAMEWORK_REPO,
            &config.upstream_branch,
            "docs",
            &stage_docs,
            true,
        )?;
        write_docs_metadata(
            &stage_docs,
            &now_utc,
            &config.upstream_branch,
            app_probe.sha.as_deref(),
            fw_probe.sha.as_deref(),
            crate_version.as_deref(),
            docs_count,
            &installed_skills,
        )?;
        replace_dir(&stage_docs, &config.docs_dir())?;
        mirror_docs_if_enabled(config)?;
    }

    let mut indexed_chunks = state.indexed_chunks;
    if needs_reindex {
        config.log_debug("rebuilding SQLite FTS5 index for upstream docs");
        let chunks = chunk_directory(&config.docs_dir(), UPSTREAM_INDEX_SCOPE)?;
        let mut store = IndexStore::open(&config.index_db_path())?;
        indexed_chunks = store.replace_scope(UPSTREAM_INDEX_SCOPE, &chunks)?;
    }

    let changed = needs_skills_sync || needs_docs_sync || needs_reindex;
    state.rust_app_sha = app_probe.sha.clone();
    state.rust_app_etag = app_probe.etag;
    state.rust_framework_sha = fw_probe.sha.clone();
    state.rust_framework_etag = fw_probe.etag;
    state.latest_crate_version = crate_version.clone();
    state.docs_count = docs_count;
    state.indexed_chunks = indexed_chunks;
    state.skills_installed = installed_skills.clone();
    state.last_error = None;
    state.consecutive_failures = 0;
    if changed {
        state.last_sync_utc = Some(now_utc.clone());
    }
    save_state(&config.state_file_path(), &state)?;

    Ok(SyncReport {
        changed,
        branch: config.upstream_branch.clone(),
        rust_app_sha: state.rust_app_sha,
        rust_framework_sha: state.rust_framework_sha,
        latest_crate_version: crate_version,
        docs_count,
        indexed_chunks,
        skills_count: installed_skills.len(),
        synced_at_utc: now_utc,
    })
}

/// Record a failed daemon sync attempt without clobbering previously synced state.
pub fn record_sync_failure(config: &AppConfig, err_msg: &str) {
    let path = config.state_file_path();
    let mut state: SyncState = load_state(&path).unwrap_or_default();
    state.branch = config.upstream_branch.clone();
    state.last_check_utc = Some(Utc::now().to_rfc3339());
    state.last_error = Some(err_msg.to_string());
    state.consecutive_failures = state.consecutive_failures.saturating_add(1);
    let _ = save_state(&path, &state);
}

#[cfg(unix)]
fn ensure_scripts_executable(skills_root: &Path) -> BoostResult<()> {
    use std::os::unix::fs::PermissionsExt;

    for entry in fs::read_dir(skills_root)? {
        let scripts_dir = entry?.path().join("scripts");
        if scripts_dir.is_dir() {
            for script in fs::read_dir(scripts_dir)? {
                let p = script?.path();
                if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("sh") {
                    let mut perms = fs::metadata(&p)?.permissions();
                    perms.set_mode(0o755);
                    fs::set_permissions(&p, perms)?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn ensure_scripts_executable(_skills_root: &Path) -> BoostResult<()> {
    Ok(())
}

fn list_skill_dir_names(src_skills: &Path) -> BoostResult<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(src_skills)? {
        let path = entry?.path();
        if path.is_dir()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
        {
            names.push(name.to_string());
        }
    }
    names.sort();
    Ok(names)
}

fn mirror_skills_if_enabled(config: &AppConfig) -> BoostResult<()> {
    match config.mirror_target {
        MirrorTarget::None => Ok(()),
        MirrorTarget::Codex => {
            mirror_skills_dir(&config.skills_cache_dir(), &config.codex_skills_dir())
        }
        MirrorTarget::Claude => {
            mirror_skills_dir(&config.skills_cache_dir(), &config.claude_skills_dir())
        }
        MirrorTarget::Auto => {
            if config.codex_home.is_dir() {
                mirror_skills_dir(&config.skills_cache_dir(), &config.codex_skills_dir())?;
            }
            if config.claude_home.is_dir() {
                mirror_skills_dir(&config.skills_cache_dir(), &config.claude_skills_dir())?;
            }
            Ok(())
        }
    }
}

fn mirror_docs_if_enabled(config: &AppConfig) -> BoostResult<()> {
    match config.mirror_target {
        MirrorTarget::Codex => {
            copy_dir_recursive(&config.docs_dir(), &config.codex_docs_mirror_dir())
        }
        MirrorTarget::Auto if config.codex_home.is_dir() => {
            copy_dir_recursive(&config.docs_dir(), &config.codex_docs_mirror_dir())
        }
        _ => Ok(()),
    }
}

fn mirror_skills_dir(src_skills: &Path, dest_skills: &Path) -> BoostResult<()> {
    fs::create_dir_all(dest_skills)?;
    for entry in fs::read_dir(src_skills)? {
        let path = entry?.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let dest = dest_skills.join(name);
        copy_dir_recursive(&path, &dest)?;
    }
    Ok(())
}

fn replace_dir(stage: &Path, dest: &Path) -> BoostResult<()> {
    if dest.exists() {
        fs::remove_dir_all(dest)?;
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(stage, dest)?;
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> BoostResult<()> {
    let stage = dst.with_file_name(format!(
        ".{}.tmp",
        dst.file_name().and_then(|n| n.to_str()).unwrap_or("sync")
    ));
    if stage.exists() {
        fs::remove_dir_all(&stage)?;
    }
    copy_tree(src, &stage)?;
    replace_dir(&stage, dst)
}

fn copy_tree(src: &Path, dst: &Path) -> BoostResult<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_tree(&src_path, &dst_path)?;
        } else if src_path.is_file() {
            fs::copy(&src_path, &dst_path)?;
            let perms = fs::metadata(&src_path)?.permissions();
            fs::set_permissions(&dst_path, perms)?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_docs_metadata(
    docs_dir: &Path,
    synced_at: &str,
    branch: &str,
    app_sha: Option<&str>,
    fw_sha: Option<&str>,
    crate_version: Option<&str>,
    docs_count: usize,
    skills: &[String],
) -> BoostResult<()> {
    let body = format!(
        "synced_at_utc={synced_at}\n\
         branch={branch}\n\
         laravel_rust_commit={}\n\
         laravel_rust_framework_commit={}\n\
         latest_crate_version={}\n\
         markdown_files={docs_count}\n\
         skills={}\n\
         managed_by=laravel-rust-boost-daemon\n\
         note=Bootstrap/planning fallback and FTS5 upstream corpus. Inside an active Laravel for Rust project with Cargo.lock, crate-bundled docs inside the project container take precedence.\n",
        app_sha.unwrap_or("unknown"),
        fw_sha.unwrap_or("unknown"),
        crate_version.unwrap_or("unknown"),
        skills.join(" "),
    );
    fs::write(docs_dir.join(DOCS_METADATA_FILE), body)?;
    Ok(())
}
