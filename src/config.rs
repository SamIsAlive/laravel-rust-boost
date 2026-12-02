//! Cross-platform runtime configuration resolved from environment variables
//! and CLI overrides (Linux, macOS, and Windows).

use crate::constants::{
    CODEX_DOCS_MIRROR_SUBDIR, CODEX_SKILLS_SUBDIR, DATA_DOCS_SUBDIR, DATA_INDEX_DB_FILE,
    DATA_SKILLS_SUBDIR, DATA_STATE_FILE, DEFAULT_CLAUDE_SUBDIR, DEFAULT_CODEX_SUBDIR,
    DEFAULT_DATA_SUBDIR, DEFAULT_MAX_BACKOFF_SECS, DEFAULT_POLL_INTERVAL_SECS, ENV_CLAUDE_HOME,
    ENV_CODEX_HOME, ENV_DATA_DIR, ENV_DEBUG, ENV_GITHUB_TOKEN, ENV_MAX_BACKOFF_SECS,
    ENV_MIRROR_TARGET, ENV_POLL_INTERVAL_SECS, ENV_PROJECT_ROOT, ENV_RUNTIME_MODE,
    ENV_UPSTREAM_BRANCH, MIN_POLL_INTERVAL_SECS, UPSTREAM_DEFAULT_BRANCH,
};
use crate::error::{BoostError, BoostResult};
use serde::{Deserialize, Serialize};
use std::env;
use std::path::{Path, PathBuf};

/// Execution backend for project commands (`laravel`, `cargo`, `rustc`, `docs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeMode {
    /// Prefer Docker Compose if the project has a running container, otherwise run on host.
    Auto,
    /// Strictly execute inside Docker Compose containers (never fall back to host).
    Docker,
    /// Strictly execute on the local host (native Linux/macOS/Windows).
    Host,
}

impl RuntimeMode {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "docker" | "container" => Self::Docker,
            "host" | "local" | "native" => Self::Host,
            _ => Self::Auto,
        }
    }
}

/// Optional client mirroring target for synced skills and reference docs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MirrorTarget {
    /// Mirror only to client directories that already exist on this machine (`~/.codex`, `~/.claude`).
    Auto,
    /// Always mirror to `$CODEX_HOME`.
    Codex,
    /// Always mirror skills to `$CLAUDE_HOME`.
    Claude,
    /// Keep synced artifacts strictly inside `data_dir` without touching client home directories.
    None,
}

impl MirrorTarget {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "codex" => Self::Codex,
            "claude" => Self::Claude,
            "none" | "off" | "false" => Self::None,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub home_dir: PathBuf,
    pub data_dir: PathBuf,
    pub codex_home: PathBuf,
    pub claude_home: PathBuf,
    pub guidelines_dir: Option<PathBuf>,
    pub upstream_branch: String,
    pub poll_interval_secs: u64,
    pub max_backoff_secs: u64,
    pub github_token: Option<String>,
    pub explicit_project: Option<PathBuf>,
    pub runtime_mode: RuntimeMode,
    pub mirror_target: MirrorTarget,
    pub debug: bool,
}

impl AppConfig {
    /// Build configuration from environment variables and optional CLI overrides.
    pub fn from_env(
        cli_project: Option<PathBuf>,
        cli_data_dir: Option<PathBuf>,
        cli_poll_secs: Option<u64>,
        cli_debug: bool,
    ) -> BoostResult<Self> {
        let home_dir = resolve_home_dir()?;

        let data_dir = cli_data_dir
            .or_else(|| env::var_os(ENV_DATA_DIR).map(PathBuf::from))
            .unwrap_or_else(|| default_data_dir(&home_dir));

        let codex_home = env::var_os(ENV_CODEX_HOME)
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir.join(DEFAULT_CODEX_SUBDIR));

        let claude_home = env::var_os(ENV_CLAUDE_HOME)
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir.join(DEFAULT_CLAUDE_SUBDIR));

        let upstream_branch = env::var(ENV_UPSTREAM_BRANCH)
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| UPSTREAM_DEFAULT_BRANCH.to_string());

        let poll_interval_secs = cli_poll_secs
            .or_else(|| parse_env_u64(ENV_POLL_INTERVAL_SECS))
            .unwrap_or(DEFAULT_POLL_INTERVAL_SECS)
            .max(MIN_POLL_INTERVAL_SECS);

        let max_backoff_secs = parse_env_u64(ENV_MAX_BACKOFF_SECS)
            .unwrap_or(DEFAULT_MAX_BACKOFF_SECS)
            .max(poll_interval_secs);

        let github_token = env::var(ENV_GITHUB_TOKEN)
            .ok()
            .filter(|v| !v.trim().is_empty());

        let explicit_project =
            cli_project.or_else(|| env::var_os(ENV_PROJECT_ROOT).map(PathBuf::from));

        let runtime_mode = env::var(ENV_RUNTIME_MODE)
            .ok()
            .map(|v| RuntimeMode::parse(&v))
            .unwrap_or(RuntimeMode::Auto);

        let mirror_target = env::var(ENV_MIRROR_TARGET)
            .ok()
            .map(|v| MirrorTarget::parse(&v))
            .unwrap_or(MirrorTarget::Auto);

        let debug = cli_debug || env::var(ENV_DEBUG).ok().as_deref() == Some("1");
        let guidelines_dir = resolve_guidelines_dir(&data_dir);

        Ok(Self {
            home_dir,
            data_dir,
            codex_home,
            claude_home,
            guidelines_dir,
            upstream_branch,
            poll_interval_secs,
            max_backoff_secs,
            github_token,
            explicit_project,
            runtime_mode,
            mirror_target,
            debug,
        })
    }

    pub fn docs_dir(&self) -> PathBuf {
        self.data_dir.join(DATA_DOCS_SUBDIR)
    }

    pub fn skills_cache_dir(&self) -> PathBuf {
        self.data_dir.join(DATA_SKILLS_SUBDIR)
    }

    pub fn index_db_path(&self) -> PathBuf {
        self.data_dir.join(DATA_INDEX_DB_FILE)
    }

    pub fn state_file_path(&self) -> PathBuf {
        self.data_dir.join(DATA_STATE_FILE)
    }

    pub fn codex_skills_dir(&self) -> PathBuf {
        self.codex_home.join(CODEX_SKILLS_SUBDIR)
    }

    pub fn codex_docs_mirror_dir(&self) -> PathBuf {
        self.codex_home.join(CODEX_DOCS_MIRROR_SUBDIR)
    }

    pub fn claude_skills_dir(&self) -> PathBuf {
        self.claude_home.join(CODEX_SKILLS_SUBDIR)
    }

    /// Log diagnostic message strictly to stderr (never stdout, preserving MCP JSON-RPC).
    pub fn log_debug(&self, msg: &str) {
        if self.debug {
            eprintln!("[laravel-rust-boost:debug] {msg}");
        }
    }
}

fn resolve_home_dir() -> BoostResult<PathBuf> {
    if let Some(home) = env::var_os("HOME").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(home));
    }
    if let Some(profile) = env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(profile));
    }
    if let (Some(drive), Some(path)) = (env::var_os("HOMEDRIVE"), env::var_os("HOMEPATH")) {
        let mut full = PathBuf::from(drive);
        full.push(path);
        return Ok(full);
    }
    Err(BoostError::Config(
        "could not resolve user home directory (neither HOME nor USERPROFILE is set)".into(),
    ))
}

fn default_data_dir(home_dir: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(local_app_data) = env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(local_app_data).join("laravel-rust-boost");
        }
        return home_dir
            .join("AppData")
            .join("Local")
            .join("laravel-rust-boost");
    }

    #[cfg(not(target_os = "windows"))]
    {
        home_dir.join(DEFAULT_DATA_SUBDIR)
    }
}

fn parse_env_u64(key: &str) -> Option<u64> {
    env::var(key).ok()?.trim().parse::<u64>().ok()
}

fn resolve_guidelines_dir(data_dir: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        candidates.push(exe_dir.join("../../guidelines"));
        candidates.push(exe_dir.join("../guidelines"));
        candidates.push(exe_dir.join("guidelines"));
    }
    candidates.push(data_dir.join("guidelines"));
    if let Ok(cwd) = env::current_dir() {
        candidates.push(cwd.join("guidelines"));
    }

    candidates
        .into_iter()
        .find(|p| p.is_dir())
        .and_then(|p| p.canonicalize().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_runtime_and_mirror_modes() {
        assert_eq!(RuntimeMode::parse("docker"), RuntimeMode::Docker);
        assert_eq!(RuntimeMode::parse("HOST"), RuntimeMode::Host);
        assert_eq!(RuntimeMode::parse("anything"), RuntimeMode::Auto);

        assert_eq!(MirrorTarget::parse("codex"), MirrorTarget::Codex);
        assert_eq!(MirrorTarget::parse("claude"), MirrorTarget::Claude);
        assert_eq!(MirrorTarget::parse("none"), MirrorTarget::None);
        assert_eq!(MirrorTarget::parse("auto"), MirrorTarget::Auto);
    }
}
