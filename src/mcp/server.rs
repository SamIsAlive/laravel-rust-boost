//! Stdio MCP JSON-RPC 2.0 server loop.
//!
//! Strictly reserves `stdout` for newline-delimited JSON-RPC responses and sends
//! all diagnostic messages to `stderr`.

use crate::config::AppConfig;
use crate::constants::{APP_NAME, APP_VERSION, MCP_PROTOCOL_VERSION, MCP_SUPPORTED_PROTOCOLS};
use crate::error::BoostResult;
use crate::indexer::store::IndexStore;
use crate::mcp::protocol::{
    ERR_INVALID_PARAMS, ERR_METHOD_NOT_FOUND, ERR_PARSE, JsonRpcRequest, JsonRpcResponse,
};
use crate::mcp::registry::tool_definitions;
use crate::mcp::tools::dispatch_tool;
use crate::project::detect::resolve_project;
use crate::project::skills::{discover_guidelines, discover_skills, read_guideline, read_skill};
use crate::storage::state::load_state;
use crate::sync::pipeline::UPSTREAM_INDEX_SCOPE;
use serde_json::{Value, json};
use std::fs;
use std::io::{self, BufRead, Write};

pub fn run_stdio_server(config: &AppConfig) -> BoostResult<()> {
    config.log_debug("starting MCP stdio server");
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line_res in stdin.lock().lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(e) => {
                let resp =
                    JsonRpcResponse::err(Value::Null, ERR_PARSE, format!("parse error: {e}"));
                write_response(&mut out, &resp)?;
                continue;
            }
        };

        // Notifications have no `id` and must not produce a JSON-RPC response.
        let Some(id) = req.id else {
            config.log_debug(&format!("received notification: {}", req.method));
            continue;
        };

        let resp = handle_request(config, id, &req.method, &req.params);
        write_response(&mut out, &resp)?;
    }

    Ok(())
}

fn write_response<W: Write>(out: &mut W, resp: &JsonRpcResponse) -> BoostResult<()> {
    serde_json::to_writer(&mut *out, resp)?;
    out.write_all(b"\n")?;
    out.flush()?;
    Ok(())
}

fn handle_request(config: &AppConfig, id: Value, method: &str, params: &Value) -> JsonRpcResponse {
    match method {
        "initialize" => {
            let requested = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(MCP_PROTOCOL_VERSION);
            let negotiated = if MCP_SUPPORTED_PROTOCOLS.contains(&requested) {
                requested
            } else {
                MCP_PROTOCOL_VERSION
            };
            JsonRpcResponse::ok(
                id,
                json!({
                    "protocolVersion": negotiated,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "subscribe": false, "listChanged": false }
                    },
                    "serverInfo": {
                        "name": APP_NAME,
                        "version": APP_VERSION
                    },
                    "instructions": "Laravel Rust Boost MCP server: use `search_docs` and `read_doc` before writing or modifying Laravel for Rust APIs, `application_info`/`list_routes`/`compiler_diagnostics` to inspect the active containerized app, and `list_skills`/`get_skill` for idiomatic workflows."
                }),
            )
        }
        "ping" => JsonRpcResponse::ok(id, json!({})),
        "tools/list" => JsonRpcResponse::ok(id, json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let Some(tool_name) = params.get("name").and_then(Value::as_str) else {
                return JsonRpcResponse::err(id, ERR_INVALID_PARAMS, "missing tool 'name'");
            };
            let tool_args = params.get("arguments").unwrap_or(&Value::Null);
            let result = dispatch_tool(config, tool_name, tool_args);
            JsonRpcResponse::ok(id, result)
        }
        "resources/list" => handle_resources_list(config, id),
        "resources/read" => handle_resources_read(config, id, params),
        other => JsonRpcResponse::err(
            id,
            ERR_METHOD_NOT_FOUND,
            format!("method not found: {other}"),
        ),
    }
}

fn handle_resources_list(config: &AppConfig, id: Value) -> JsonRpcResponse {
    let mut resources = vec![json!({
        "uri": "laravel-rust://status",
        "name": "Laravel Rust Boost Status",
        "mimeType": "application/json",
        "description": "Live sync state, upstream commits, and index counts."
    })];

    if let Ok(guidelines) = discover_guidelines(config) {
        for g in guidelines {
            resources.push(json!({
                "uri": format!("laravel-rust://guidelines/{}", g.name),
                "name": format!("Guideline: {}", g.name),
                "mimeType": "text/markdown",
                "description": format!("Laravel Rust Boost guideline ({})", g.name)
            }));
        }
    }

    let proj = resolve_project(config, None).ok();
    if let Ok(skills) = discover_skills(config, proj.as_ref()) {
        for s in skills {
            resources.push(json!({
                "uri": format!("laravel-rust://skills/{}", s.name),
                "name": format!("Skill: {}", s.name),
                "mimeType": "text/markdown",
                "description": s.description
            }));
        }
    }

    if let Ok(store) = IndexStore::open(&config.index_db_path())
        && let Ok(docs) = store.list_docs(Some(UPSTREAM_INDEX_SCOPE))
    {
        for d in docs {
            resources.push(json!({
                "uri": format!("laravel-rust://docs/{}", d.file_name),
                "name": format!("Doc: {}", d.doc_title),
                "mimeType": "text/markdown",
                "description": format!("Official Laravel for Rust guide ({})", d.file_name)
            }));
        }
    }

    JsonRpcResponse::ok(id, json!({ "resources": resources }))
}

fn handle_resources_read(config: &AppConfig, id: Value, params: &Value) -> JsonRpcResponse {
    let Some(uri) = params.get("uri").and_then(Value::as_str) else {
        return JsonRpcResponse::err(id, ERR_INVALID_PARAMS, "missing resource 'uri'");
    };

    if uri == "laravel-rust://status" {
        let state = load_state(&config.state_file_path()).unwrap_or_default();
        let text = serde_json::to_string_pretty(&state).unwrap_or_else(|_| "{}".into());
        return JsonRpcResponse::ok(
            id,
            json!({
                "contents": [{ "uri": uri, "mimeType": "application/json", "text": text }]
            }),
        );
    }

    if let Some(name) = uri.strip_prefix("laravel-rust://guidelines/") {
        return match read_guideline(config, name) {
            Ok((_, text)) => JsonRpcResponse::ok(
                id,
                json!({ "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": text }] }),
            ),
            Err(e) => JsonRpcResponse::err(id, ERR_INVALID_PARAMS, e.to_string()),
        };
    }

    if let Some(name) = uri.strip_prefix("laravel-rust://skills/") {
        let proj = resolve_project(config, None).ok();
        return match read_skill(config, proj.as_ref(), name) {
            Ok((_, text)) => JsonRpcResponse::ok(
                id,
                json!({ "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": text }] }),
            ),
            Err(e) => JsonRpcResponse::err(id, ERR_INVALID_PARAMS, e.to_string()),
        };
    }

    if let Some(file) = uri.strip_prefix("laravel-rust://docs/") {
        if file.contains('/') || file.contains("..") {
            return JsonRpcResponse::err(id, ERR_INVALID_PARAMS, "invalid doc URI");
        }
        let path = config.docs_dir().join(file);
        return match fs::read_to_string(path) {
            Ok(text) => JsonRpcResponse::ok(
                id,
                json!({ "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": text }] }),
            ),
            Err(e) => JsonRpcResponse::err(id, ERR_INVALID_PARAMS, format!("doc read failed: {e}")),
        };
    }

    JsonRpcResponse::err(
        id,
        ERR_INVALID_PARAMS,
        format!("unsupported resource URI: {uri}"),
    )
}
