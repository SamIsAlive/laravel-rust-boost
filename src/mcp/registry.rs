//! Declarative MCP tool catalog.
//!
//! Adding a new Boost tool requires registering its schema here and implementing
//! its handler in `src/mcp/tools.rs`.

use serde_json::{Value, json};

pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "search_docs",
            "description": "BM25 full-text search across official Laravel for Rust Markdown documentation (kept continuously updated by the background daemon). Always use this before writing or modifying Laravel for Rust APIs.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Search terms, macro names, traits, or concepts (e.g. 'laravel::input validation', 'durable workflows', 'route model binding')."
                    },
                    "topic": {
                        "type": "string",
                        "description": "Optional guide filename filter (e.g. 'routing', 'models.md', 'workflows')."
                    },
                    "limit": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 25,
                        "description": "Maximum number of ranked sections to return (default 8)."
                    }
                },
                "required": ["query"]
            }
        },
        {
            "name": "read_doc",
            "description": "Read a specific Laravel for Rust documentation guide (e.g. 'routing.md', 'models.md', 'workflows.md'). Prefers the active project container's version-matched crate docs when available, falling back to the synced local corpus.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "file": {
                        "type": "string",
                        "description": "Guide filename (e.g. 'validation.md' or 'validation')."
                    },
                    "section": {
                        "type": "string",
                        "description": "Optional heading substring to return only matching section(s)."
                    },
                    "project_path": {
                        "type": "string",
                        "description": "Optional absolute path to a Laravel for Rust project for container crate docs lookup."
                    }
                },
                "required": ["file"]
            }
        },
        {
            "name": "list_docs",
            "description": "List all indexed Laravel for Rust documentation guides and their section counts.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "application_info",
            "description": "Inspect the active Laravel for Rust project: Cargo.toml, locked laravel-rust version in Cargo.lock, enabled features, routes/models/migrations files, Compose topology, and container rustc version.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": {
                        "type": "string",
                        "description": "Optional absolute path to the project root."
                    }
                }
            }
        },
        {
            "name": "list_routes",
            "description": "List application routes via `laravel route:list` inside the project's Docker Compose app container (or list `src/routes/` files if no container is running).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": {
                        "type": "string",
                        "description": "Optional absolute path to the project root."
                    }
                }
            }
        },
        {
            "name": "list_commands",
            "description": "List console commands via `laravel list` inside the project's Docker Compose app container.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": {
                        "type": "string",
                        "description": "Optional absolute path to the project root."
                    }
                }
            }
        },
        {
            "name": "compiler_diagnostics",
            "description": "Run `cargo check` or `cargo clippy --all-targets` in JSON mode inside the project's Docker Compose app container and return structured Rust compiler errors and warnings.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "clippy": {
                        "type": "boolean",
                        "description": "Run `cargo clippy --all-targets` instead of `cargo check` (default false)."
                    },
                    "project_path": {
                        "type": "string",
                        "description": "Optional absolute path to the project root."
                    }
                }
            }
        },
        {
            "name": "database_schema",
            "description": "Inspect the project's database schema from `database/migrations/`, `src/models/`, and optional container `laravel schema:dump`.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "include_migration_contents": {
                        "type": "boolean",
                        "description": "Include migration file snippets (default true)."
                    },
                    "project_path": {
                        "type": "string",
                        "description": "Optional absolute path to the project root."
                    }
                }
            }
        },
        {
            "name": "database_query",
            "description": "Execute a strictly read-only SQL query (SELECT/WITH/EXPLAIN/SHOW/PRAGMA only) against the project's Compose `db` container.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "sql": {
                        "type": "string",
                        "description": "Single read-only SQL query."
                    },
                    "project_path": {
                        "type": "string",
                        "description": "Optional absolute path to the project root."
                    }
                },
                "required": ["sql"]
            }
        },
        {
            "name": "recent_logs",
            "description": "Fetch bounded recent logs from the project's Docker Compose service (defaults to app).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "service": {
                        "type": "string",
                        "description": "Optional Compose service name (e.g. 'app', 'worker', 'reverb')."
                    },
                    "lines": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 500,
                        "description": "Number of trailing log lines (default 120)."
                    },
                    "project_path": {
                        "type": "string",
                        "description": "Optional absolute path to the project root."
                    }
                }
            }
        },
        {
            "name": "list_skills",
            "description": "List available Laravel for Rust skills (project `.agents/skills/` overrides global skills) and Boost guidelines.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": {
                        "type": "string",
                        "description": "Optional absolute path to the project root."
                    }
                }
            }
        },
        {
            "name": "get_skill",
            "description": "Read the full Markdown instructions of a specific Laravel for Rust skill or Boost guideline.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": {
                        "type": "string",
                        "description": "Skill name (e.g. 'writing-laravel-rust-apps', 'database-and-models') or guideline name."
                    },
                    "kind": {
                        "type": "string",
                        "enum": ["skill", "guideline"],
                        "description": "Whether to read a skill or a guideline (default 'skill')."
                    },
                    "project_path": {
                        "type": "string",
                        "description": "Optional absolute path to the project root."
                    }
                },
                "required": ["name"]
            }
        },
        {
            "name": "boost_status",
            "description": "Return live status of the Laravel Rust Boost daemon, synced upstream commit SHAs, latest crates.io laravel-rust version, indexed docs/chunks count, and active project detection.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": {
                        "type": "string",
                        "description": "Optional absolute path to the project root."
                    }
                }
            }
        }
    ])
}
