//! Scoped Docker Compose bridge for container-first Laravel for Rust projects.
//!
//! Honors the host's container isolation rule: Rust/Cargo, `laravel` CLI, and DB
//! inspection execute inside the resolved project's Compose service, never leaking
//! into unrelated running stacks.

use crate::constants::{
    ALLOWED_READONLY_SQL_PREFIXES, DEFAULT_APP_SERVICES, DEFAULT_DB_SERVICES,
    FORBIDDEN_SQL_KEYWORDS, MAX_DOC_READ_BYTES, MAX_LOG_LINES, MAX_SQL_RESULT_BYTES,
    PROJECT_DOCS_PATH_SCRIPT,
};
use crate::error::{BoostError, BoostResult};
use crate::types::ProjectContext;
use serde::Serialize;
use std::process::{Command, Output};

#[derive(Debug, Clone, Serialize)]
pub struct CommandOutput {
    pub service: String,
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// List services defined in the project's Compose file.
pub fn list_compose_services(project: &ProjectContext) -> BoostResult<Vec<String>> {
    let compose_file = project.compose_file.as_ref().ok_or_else(|| {
        BoostError::Docker(format!(
            "no docker-compose file found in '{}'",
            project.project_root.display()
        ))
    })?;

    let out = Command::new("docker")
        .current_dir(&project.project_root)
        .args(["compose", "-f"])
        .arg(compose_file)
        .args(["config", "--services"])
        .output()
        .map_err(|e| BoostError::Docker(format!("failed running docker compose config: {e}")))?;

    if !out.status.success() {
        return Err(BoostError::Docker(format!(
            "docker compose config --services failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }

    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(ToOwned::to_owned)
        .collect())
}

/// Resolve the target app service (explicit `.env.mcp` override or unambiguous default).
pub fn resolve_app_service(project: &ProjectContext) -> BoostResult<String> {
    if let Some(svc) = &project.app_service {
        return Ok(svc.clone());
    }
    let services = list_compose_services(project)?;
    for candidate in DEFAULT_APP_SERVICES {
        if services.iter().any(|s| s == candidate) {
            return Ok((*candidate).to_string());
        }
    }
    Err(BoostError::Docker(format!(
        "could not resolve app service from {:?}; set MCP_SERVICE in .env.mcp",
        services
    )))
}

/// Resolve the target database service.
pub fn resolve_db_service(project: &ProjectContext) -> BoostResult<String> {
    if let Some(svc) = &project.db_service {
        return Ok(svc.clone());
    }
    let services = list_compose_services(project)?;
    for candidate in DEFAULT_DB_SERVICES {
        if services.iter().any(|s| s == candidate) {
            return Ok((*candidate).to_string());
        }
    }
    Err(BoostError::Docker(format!(
        "could not resolve db service from {:?}; set MCP_DB_SERVICE in .env.mcp",
        services
    )))
}

/// Execute a non-interactive command inside the project's Compose service.
pub fn exec_in_service(
    project: &ProjectContext,
    service: &str,
    cmd_args: &[&str],
) -> BoostResult<CommandOutput> {
    let compose_file = project.compose_file.as_ref().ok_or_else(|| {
        BoostError::Docker(format!(
            "no docker-compose file found in '{}'",
            project.project_root.display()
        ))
    })?;

    let mut cmd = Command::new("docker");
    cmd.current_dir(&project.project_root)
        .args(["compose", "-f"])
        .arg(compose_file)
        .args(["exec", "-T"]);

    if let Some(wd) = &project.workdir {
        cmd.args(["-w", wd]);
    }

    cmd.arg(service).args(cmd_args);

    let out = cmd
        .output()
        .map_err(|e| BoostError::Docker(format!("failed running docker compose exec: {e}")))?;

    Ok(format_output(service, out))
}

/// Resolve the installed `laravel-rust` crate's bundled `docs/` directory inside the app container.
pub fn resolve_container_crate_docs_dir(project: &ProjectContext) -> BoostResult<String> {
    let service = resolve_app_service(project)?;
    let out = exec_in_service(project, &service, &["sh", PROJECT_DOCS_PATH_SCRIPT])?;
    if out.exit_code != 0 {
        return Err(BoostError::Docker(format!(
            "docs-path.sh exited with {}: {}",
            out.exit_code,
            out.stderr.trim()
        )));
    }
    let path = out.stdout.trim().to_string();
    if path.is_empty() {
        return Err(BoostError::Docker(
            "docs-path.sh returned an empty path".into(),
        ));
    }
    Ok(path)
}

/// Read a single Markdown guide directly from the project's container-bundled crate docs.
pub fn read_container_doc(project: &ProjectContext, file_name: &str) -> BoostResult<String> {
    if file_name.contains('/') || file_name.contains("..") || !file_name.ends_with(".md") {
        return Err(BoostError::InvalidInput(format!(
            "invalid doc filename: '{file_name}'"
        )));
    }
    let docs_dir = resolve_container_crate_docs_dir(project)?;
    let service = resolve_app_service(project)?;
    let full_path = format!("{}/{}", docs_dir.trim_end_matches('/'), file_name);
    let out = exec_in_service(project, &service, &["cat", &full_path])?;
    if out.exit_code != 0 {
        return Err(BoostError::NotFound(format!(
            "doc '{file_name}' not found in container crate docs ({})",
            out.stderr.trim()
        )));
    }
    Ok(truncate_utf8(&out.stdout, MAX_DOC_READ_BYTES))
}

/// Run a Laravel for Rust console command inside `app`, falling back to `cargo run --` if needed.
pub fn run_laravel_command(
    project: &ProjectContext,
    subcommand: &str,
) -> BoostResult<CommandOutput> {
    let service = resolve_app_service(project)?;
    let shell_cmd = format!(
        "if command -v laravel >/dev/null 2>&1; then laravel {subcommand}; else cargo run --quiet -- {subcommand}; fi"
    );
    exec_in_service(project, &service, &["sh", "-lc", &shell_cmd])
}

/// Run `cargo check` or `cargo clippy` in JSON diagnostic mode inside the app container.
pub fn run_compiler_diagnostics(
    project: &ProjectContext,
    use_clippy: bool,
) -> BoostResult<CommandOutput> {
    let service = resolve_app_service(project)?;
    let args: &[&str] = if use_clippy {
        &["cargo", "clippy", "--all-targets", "--message-format=json"]
    } else {
        &["cargo", "check", "--all-targets", "--message-format=json"]
    };
    exec_in_service(project, &service, args)
}

/// Tail bounded logs from a Compose service (defaults to the resolved app service).
pub fn read_recent_logs(
    project: &ProjectContext,
    service_override: Option<&str>,
    lines: usize,
) -> BoostResult<CommandOutput> {
    let compose_file = project.compose_file.as_ref().ok_or_else(|| {
        BoostError::Docker(format!(
            "no docker-compose file found in '{}'",
            project.project_root.display()
        ))
    })?;
    let service = match service_override {
        Some(s) if !s.trim().is_empty() => s.trim().to_string(),
        _ => resolve_app_service(project)?,
    };
    let tail = lines.clamp(1, MAX_LOG_LINES).to_string();

    let out = Command::new("docker")
        .current_dir(&project.project_root)
        .args(["compose", "-f"])
        .arg(compose_file)
        .args(["logs", "--no-color", "--tail", &tail, &service])
        .output()
        .map_err(|e| BoostError::Docker(format!("failed running docker compose logs: {e}")))?;

    Ok(format_output(&service, out))
}

/// Validate that a SQL string is strictly read-only (single statement, safe prefix, no write DDL/DML).
pub fn validate_readonly_sql(sql: &str) -> BoostResult<String> {
    let trimmed = sql.trim();
    if trimmed.is_empty() {
        return Err(BoostError::InvalidInput("SQL query cannot be empty".into()));
    }

    // Reject multi-statement queries (allow at most one trailing semicolon).
    let without_trailing = trimmed.trim_end_matches(';').trim();
    if without_trailing.contains(';') {
        return Err(BoostError::PolicyRejected(
            "multiple SQL statements are not allowed in read-only database_query".into(),
        ));
    }

    let first_word = without_trailing
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();

    if !ALLOWED_READONLY_SQL_PREFIXES.contains(&first_word.as_str()) {
        return Err(BoostError::PolicyRejected(format!(
            "only read-only queries ({}) are permitted; got '{first_word}'",
            ALLOWED_READONLY_SQL_PREFIXES.join(", ")
        )));
    }

    // Check forbidden keywords on token boundaries.
    for token in without_trailing.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
        let upper = token.to_ascii_uppercase();
        if FORBIDDEN_SQL_KEYWORDS.contains(&upper.as_str()) {
            return Err(BoostError::PolicyRejected(format!(
                "forbidden SQL keyword '{upper}' rejected in read-only database_query"
            )));
        }
    }

    Ok(without_trailing.to_string())
}

/// Execute a validated read-only SQL query inside the project's `db` container (Postgres/MySQL/SQLite).
pub fn run_readonly_sql(project: &ProjectContext, sql: &str) -> BoostResult<CommandOutput> {
    let safe_sql = validate_readonly_sql(sql)?;
    let db_service = resolve_db_service(project)?;

    // Detect engine inside the container using container-resident env vars (never logging credentials).
    let probe_script = r#"
if command -v psql >/dev/null 2>&1; then
  PGOPTIONS='-c default_transaction_read_only=on' psql -U "${POSTGRES_USER:-postgres}" -d "${POSTGRES_DB:-postgres}" -v ON_ERROR_STOP=1 -c "$BOOST_SQL"
elif command -v mysql >/dev/null 2>&1; then
  mysql -u "${MYSQL_USER:-root}" ${MYSQL_PASSWORD:+-p"$MYSQL_PASSWORD"} "${MYSQL_DATABASE:-}" -e "$BOOST_SQL"
elif command -v sqlite3 >/dev/null 2>&1 && [ -n "${DB_DATABASE:-}" ]; then
  sqlite3 -readonly "$DB_DATABASE" "$BOOST_SQL"
else
  echo "No supported SQL client (psql/mysql/sqlite3) detected in db container" >&2
  exit 127
fi
"#;

    let compose_file = project
        .compose_file
        .as_ref()
        .ok_or_else(|| BoostError::Docker("no docker-compose file found in project".into()))?;

    let out = Command::new("docker")
        .current_dir(&project.project_root)
        .args(["compose", "-f"])
        .arg(compose_file)
        .args([
            "exec",
            "-T",
            "-e",
            &format!("BOOST_SQL={safe_sql}"),
            &db_service,
            "sh",
            "-c",
            probe_script,
        ])
        .output()
        .map_err(|e| BoostError::Docker(format!("failed running read-only SQL: {e}")))?;

    let mut formatted = format_output(&db_service, out);
    formatted.stdout = truncate_utf8(&formatted.stdout, MAX_SQL_RESULT_BYTES);
    Ok(formatted)
}

fn format_output(service: &str, out: Output) -> CommandOutput {
    CommandOutput {
        service: service.to_string(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_readonly_sql_and_rejects_mutations() {
        assert!(validate_readonly_sql("SELECT id, email FROM users LIMIT 10;").is_ok());
        assert!(
            validate_readonly_sql("WITH active AS (SELECT * FROM posts) SELECT * FROM active")
                .is_ok()
        );
        assert!(validate_readonly_sql("DELETE FROM users").is_err());
        assert!(validate_readonly_sql("SELECT 1; DROP TABLE users;").is_err());
        assert!(
            validate_readonly_sql("WITH x AS (DELETE FROM users RETURNING *) SELECT * FROM x")
                .is_err()
        );
    }
}
