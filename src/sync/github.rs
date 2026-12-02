//! Upstream GitHub and crates.io HTTP client using conditional ETag requests
//! and pure-Rust `.tar.gz` extraction with path-traversal protection.

use crate::constants::{
    CRATES_IO_API_BASE, GITHUB_API_BASE, GITHUB_ARCHIVE_BASE, HTTP_TIMEOUT_SECS, HTTP_USER_AGENT,
};
use crate::error::{BoostError, BoostResult};
use flate2::read::GzDecoder;
use serde::Deserialize;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use tar::Archive;

#[derive(Debug, Clone)]
pub struct CommitProbe {
    pub changed: bool,
    pub sha: Option<String>,
    pub etag: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubCommitResponse {
    sha: String,
}

#[derive(Debug, Deserialize)]
struct CratesIoResponse {
    #[serde(rename = "crate")]
    krate: CratesIoCrate,
}

#[derive(Debug, Deserialize)]
struct CratesIoCrate {
    max_version: String,
}

pub struct UpstreamClient {
    agent: ureq::Agent,
    github_token: Option<String>,
}

impl UpstreamClient {
    pub fn new(github_token: Option<String>) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
            .user_agent(HTTP_USER_AGENT)
            .build();
        Self {
            agent,
            github_token,
        }
    }

    /// Probe latest branch commit using GitHub conditional `If-None-Match` (ETag).
    /// HTTP 304 responses do not count against GitHub's unauthenticated rate limit.
    pub fn probe_commit(
        &self,
        repo: &str,
        branch: &str,
        previous_sha: Option<&str>,
        previous_etag: Option<&str>,
    ) -> BoostResult<CommitProbe> {
        let url = format!("{GITHUB_API_BASE}/repos/{repo}/commits/{branch}");
        let mut req = self
            .agent
            .get(&url)
            .set("Accept", "application/vnd.github+json");
        if let Some(token) = &self.github_token {
            req = req.set("Authorization", &format!("Bearer {token}"));
        }
        if let Some(etag) = previous_etag {
            req = req.set("If-None-Match", etag);
        }

        match req.call() {
            Ok(resp) => {
                if resp.status() == 304 {
                    return Ok(CommitProbe {
                        changed: false,
                        sha: previous_sha.map(ToOwned::to_owned),
                        etag: previous_etag.map(ToOwned::to_owned),
                    });
                }
                let etag = resp.header("etag").map(ToOwned::to_owned);
                let body: GithubCommitResponse = resp.into_json().map_err(|e| {
                    BoostError::Http(format!("failed parsing commit JSON for {repo}: {e}"))
                })?;
                let changed = previous_sha.map(|s| s != body.sha).unwrap_or(true);
                Ok(CommitProbe {
                    changed,
                    sha: Some(body.sha),
                    etag,
                })
            }
            Err(ureq::Error::Status(304, _)) => Ok(CommitProbe {
                changed: false,
                sha: previous_sha.map(ToOwned::to_owned),
                etag: previous_etag.map(ToOwned::to_owned),
            }),
            Err(e) => Err(BoostError::Http(format!(
                "commit probe failed for {repo}@{branch}: {e}"
            ))),
        }
    }

    /// Query crates.io for the latest published `laravel-rust` version (best-effort).
    pub fn fetch_latest_crate_version(&self, crate_name: &str) -> BoostResult<String> {
        let url = format!("{CRATES_IO_API_BASE}/{crate_name}");
        let resp = self.agent.get(&url).call().map_err(|e| {
            BoostError::Http(format!("crates.io lookup failed for {crate_name}: {e}"))
        })?;
        let body: CratesIoResponse = resp
            .into_json()
            .map_err(|e| BoostError::Http(format!("crates.io JSON parse failed: {e}")))?;
        Ok(body.krate.max_version)
    }

    /// Download a branch tarball from GitHub and extract only files matching `subpath_prefix`
    /// into `dest_dir`, stripping the archive root + prefix safely.
    pub fn download_subpath_from_tarball(
        &self,
        repo: &str,
        branch: &str,
        subpath_prefix: &str,
        dest_dir: &Path,
        only_markdown: bool,
    ) -> BoostResult<usize> {
        let url = format!("{GITHUB_ARCHIVE_BASE}/{repo}/archive/refs/heads/{branch}.tar.gz");
        let mut req = self.agent.get(&url);
        if let Some(token) = &self.github_token {
            req = req.set("Authorization", &format!("Bearer {token}"));
        }
        let resp = req.call().map_err(|e| {
            BoostError::Http(format!("tarball download failed for {repo}@{branch}: {e}"))
        })?;

        let mut bytes = Vec::new();
        resp.into_reader()
            .read_to_end(&mut bytes)
            .map_err(|e| BoostError::Http(format!("reading tarball stream failed: {e}")))?;

        fs::create_dir_all(dest_dir)?;
        let decoder = GzDecoder::new(bytes.as_slice());
        let mut archive = Archive::new(decoder);
        let normalized_prefix = subpath_prefix.trim_matches('/');
        let mut extracted = 0usize;

        for entry_res in archive.entries()? {
            let mut entry = entry_res?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let entry_path = entry.path()?.into_owned();
            let Some(rel_path) = strip_archive_root_and_prefix(&entry_path, normalized_prefix)
            else {
                continue;
            };
            if only_markdown {
                if rel_path.components().count() != 1 {
                    continue;
                }
                if rel_path.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
            }

            let out_path = dest_dir.join(&rel_path);
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            entry.unpack(&out_path)?;
            extracted += 1;
        }

        if extracted == 0 {
            return Err(BoostError::Sync(format!(
                "no files matched '{subpath_prefix}' in {repo}@{branch}"
            )));
        }
        Ok(extracted)
    }
}

fn strip_archive_root_and_prefix(entry_path: &Path, prefix: &str) -> Option<PathBuf> {
    let mut comps = entry_path.components();
    // Skip top-level `<repo>-<branch>` directory.
    comps.next()?;
    let after_root: PathBuf = comps.collect();
    let stripped = after_root.strip_prefix(prefix).ok()?;

    // Reject path traversal or absolute paths.
    let mut safe = PathBuf::new();
    for comp in stripped.components() {
        match comp {
            Component::Normal(seg) => safe.push(seg),
            _ => return None,
        }
    }
    if safe.as_os_str().is_empty() {
        None
    } else {
        Some(safe)
    }
}
