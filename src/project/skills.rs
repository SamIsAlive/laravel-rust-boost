//! Skill and guideline discovery for Laravel for Rust.
//!
//! Precedence:
//! 1. Active project's `.agents/skills/<name>/SKILL.md`
//! 2. Synced global cache (`$DATA_DIR/skills` and `$CODEX_HOME/skills`)

use crate::config::AppConfig;
use crate::error::{BoostError, BoostResult};
use crate::types::{GuidelineDescriptor, ProjectContext, SkillDescriptor};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Discover all Laravel for Rust skills, preferring project-local overrides.
pub fn discover_skills(
    config: &AppConfig,
    project: Option<&ProjectContext>,
) -> BoostResult<Vec<SkillDescriptor>> {
    let mut by_name: BTreeMap<String, SkillDescriptor> = BTreeMap::new();

    // 1. Synced upstream cache (lowest precedence)
    scan_skills_dir(&config.skills_cache_dir(), "synced-cache", &mut by_name);

    // 2. Global Codex skills matching Laravel for Rust
    scan_matching_codex_skills(&config.codex_skills_dir(), &mut by_name);

    // 3. Project-local `.agents/skills/` (highest precedence)
    if let Some(proj) = project
        && let Some(proj_skills) = &proj.project_skills_dir
    {
        scan_skills_dir(proj_skills, "project", &mut by_name);
    }

    Ok(by_name.into_values().collect())
}

/// Read the full Markdown body of a skill by name.
pub fn read_skill(
    config: &AppConfig,
    project: Option<&ProjectContext>,
    name: &str,
) -> BoostResult<(SkillDescriptor, String)> {
    let clean = name.trim();
    if clean.is_empty() || clean.contains('/') || clean.contains("..") {
        return Err(BoostError::InvalidInput(format!(
            "invalid skill name: '{name}'"
        )));
    }

    let skills = discover_skills(config, project)?;
    let desc = skills
        .into_iter()
        .find(|s| s.name == clean)
        .ok_or_else(|| BoostError::NotFound(format!("skill '{clean}' not found")))?;

    let content = fs::read_to_string(&desc.path)?;
    Ok((desc, content))
}

/// Discover bundled Laravel Rust Boost guidelines (`guidelines/*.md`).
pub fn discover_guidelines(config: &AppConfig) -> BoostResult<Vec<GuidelineDescriptor>> {
    let Some(dir) = &config.guidelines_dir else {
        return Ok(Vec::new());
    };
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file()
            && path.extension().and_then(|e| e.to_str()) == Some("md")
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        {
            out.push(GuidelineDescriptor {
                name: stem.to_string(),
                path,
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

pub fn read_guideline(
    config: &AppConfig,
    name: &str,
) -> BoostResult<(GuidelineDescriptor, String)> {
    let clean = name.trim().trim_end_matches(".md");
    let guidelines = discover_guidelines(config)?;
    let desc = guidelines
        .into_iter()
        .find(|g| g.name == clean)
        .ok_or_else(|| BoostError::NotFound(format!("guideline '{clean}' not found")))?;
    let content = fs::read_to_string(&desc.path)?;
    Ok((desc, content))
}

fn scan_skills_dir(root: &Path, origin: &str, out: &mut BTreeMap<String, SkillDescriptor>) {
    if !root.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let skill_md = entry.path().join("SKILL.md");
        if !skill_md.is_file() {
            continue;
        }
        let Some(dir_name) = entry.file_name().into_string().ok() else {
            continue;
        };
        let (name, description) = parse_skill_frontmatter(&skill_md, &dir_name);
        out.insert(
            name.clone(),
            SkillDescriptor {
                name,
                description,
                origin: origin.to_string(),
                path: skill_md,
            },
        );
    }
}

fn scan_matching_codex_skills(root: &Path, out: &mut BTreeMap<String, SkillDescriptor>) {
    if !root.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let skill_md = entry.path().join("SKILL.md");
        if !skill_md.is_file() {
            continue;
        }
        let Some(dir_name) = entry.file_name().into_string().ok() else {
            continue;
        };
        let (name, description) = parse_skill_frontmatter(&skill_md, &dir_name);
        let lower_desc = description.to_lowercase();
        let lower_name = name.to_lowercase();
        if lower_desc.contains("laravel for rust") || lower_name.contains("laravel-rust") {
            out.insert(
                name.clone(),
                SkillDescriptor {
                    name,
                    description,
                    origin: "codex-global".to_string(),
                    path: skill_md,
                },
            );
        }
    }
}

fn parse_skill_frontmatter(path: &Path, fallback_name: &str) -> (String, String) {
    let Ok(raw) = fs::read_to_string(path) else {
        return (fallback_name.to_string(), String::new());
    };
    let mut name = fallback_name.to_string();
    let mut description = String::new();
    let mut lines = raw.lines();
    if lines.next().map(str::trim) != Some("---") {
        return (name, description);
    }
    for line in lines {
        let trimmed = line.trim();
        if trimmed == "---" {
            break;
        }
        if let Some(val) = trimmed.strip_prefix("name:") {
            let v = val.trim().trim_matches('"').trim_matches('\'');
            if !v.is_empty() {
                name = v.to_string();
            }
        } else if let Some(val) = trimmed.strip_prefix("description:") {
            description = val.trim().trim_matches('"').trim_matches('\'').to_string();
        }
    }
    (name, description)
}
