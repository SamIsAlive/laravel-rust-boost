//! Heading-aware Markdown chunker for Laravel for Rust documentation guides.
//!
//! Splits each `.md` file by `##` / `###` headings while respecting fenced code
//! blocks (` ``` `), preserving exact section anchors and keeping chunks bounded
//! for high-signal BM25 search results.

use crate::constants::MAX_CHUNK_CHARS;
use crate::error::BoostResult;
use crate::types::DocChunk;
use std::fs;
use std::path::Path;

/// Chunk all top-level `.md` files in `docs_dir` under a given `source_scope`.
pub fn chunk_directory(docs_dir: &Path, source_scope: &str) -> BoostResult<Vec<DocChunk>> {
    if !docs_dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut entries: Vec<_> = fs::read_dir(docs_dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("md"))
        .collect();
    entries.sort();

    let mut chunks = Vec::new();
    for path in entries {
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown.md")
            .to_string();
        let raw = fs::read_to_string(&path)?;
        chunks.extend(chunk_markdown(&file_name, &raw, source_scope));
    }
    Ok(chunks)
}

/// Chunk a single Markdown document into searchable heading-scoped sections.
pub fn chunk_markdown(file_name: &str, markdown: &str, source_scope: &str) -> Vec<DocChunk> {
    let mut doc_title = file_name.trim_end_matches(".md").to_string();
    let mut current_heading = String::from("Overview");
    let mut current_anchor = String::new();
    let mut pending_anchor = String::new();
    let mut buffer = String::new();
    let mut in_code_fence = false;
    let mut chunks = Vec::new();

    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
        }

        if !in_code_fence {
            if let Some(title) = trimmed.strip_prefix("# ") {
                let clean = title.trim();
                if !clean.is_empty() {
                    doc_title = clean.to_string();
                }
                continue;
            } else if let Some(anchor) = extract_html_anchor(trimmed) {
                pending_anchor = anchor;
                continue;
            } else if is_section_heading(trimmed) {
                flush_section(
                    &mut chunks,
                    file_name,
                    &doc_title,
                    &current_heading,
                    &current_anchor,
                    &mut buffer,
                    source_scope,
                );
                let next_heading = strip_heading_hashes(trimmed);
                let next_anchor = if !pending_anchor.is_empty() {
                    std::mem::take(&mut pending_anchor)
                } else {
                    slugify(&next_heading)
                };
                current_heading = next_heading;
                current_anchor = next_anchor;
                continue;
            }
        }

        if !buffer.is_empty() {
            buffer.push('\n');
        }
        buffer.push_str(line);
    }

    flush_section(
        &mut chunks,
        file_name,
        &doc_title,
        &current_heading,
        &current_anchor,
        &mut buffer,
        source_scope,
    );

    chunks
}

fn is_section_heading(trimmed: &str) -> bool {
    trimmed.starts_with("## ") || trimmed.starts_with("### ") || trimmed.starts_with("#### ")
}

fn strip_heading_hashes(trimmed: &str) -> String {
    trimmed.trim_start_matches('#').trim().to_string()
}

fn extract_html_anchor(trimmed: &str) -> Option<String> {
    let start = trimmed.find("<a name=\"")?;
    let rest = &trimmed[start + 9..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn slugify(input: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    slug.trim_end_matches('-').to_string()
}

fn flush_section(
    out: &mut Vec<DocChunk>,
    file_name: &str,
    doc_title: &str,
    heading: &str,
    anchor: &str,
    buffer: &mut String,
    source_scope: &str,
) {
    let text = buffer.trim();
    if text.is_empty() {
        buffer.clear();
        return;
    }

    // Split oversized sections on paragraph boundaries so snippets stay crisp.
    if text.chars().count() <= MAX_CHUNK_CHARS {
        out.push(DocChunk {
            file_name: file_name.to_string(),
            doc_title: doc_title.to_string(),
            section_heading: heading.to_string(),
            anchor: if anchor.is_empty() {
                slugify(heading)
            } else {
                anchor.to_string()
            },
            content: text.to_string(),
            source_scope: source_scope.to_string(),
        });
    } else {
        let mut part = String::new();
        let mut part_idx = 1usize;
        for paragraph in text.split("\n\n") {
            if !part.is_empty()
                && part.chars().count() + paragraph.chars().count() + 2 > MAX_CHUNK_CHARS
            {
                out.push(DocChunk {
                    file_name: file_name.to_string(),
                    doc_title: doc_title.to_string(),
                    section_heading: format!("{heading} (part {part_idx})"),
                    anchor: if anchor.is_empty() {
                        slugify(heading)
                    } else {
                        anchor.to_string()
                    },
                    content: part.trim().to_string(),
                    source_scope: source_scope.to_string(),
                });
                part.clear();
                part_idx += 1;
            }
            if !part.is_empty() {
                part.push_str("\n\n");
            }
            part.push_str(paragraph);
        }
        if !part.trim().is_empty() {
            out.push(DocChunk {
                file_name: file_name.to_string(),
                doc_title: doc_title.to_string(),
                section_heading: if part_idx > 1 {
                    format!("{heading} (part {part_idx})")
                } else {
                    heading.to_string()
                },
                anchor: if anchor.is_empty() {
                    slugify(heading)
                } else {
                    anchor.to_string()
                },
                content: part.trim().to_string(),
                source_scope: source_scope.to_string(),
            });
        }
    }

    buffer.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_headings_and_ignores_code_fence_comments() {
        let md = r#"# Validation

<a name="introduction"></a>
## Introduction

Laravel for Rust uses typed structs.

```rust
// ## Not a heading
#[laravel::input]
pub struct StorePost {}
```

## Custom Rules

Define custom rules cleanly.
"#;
        let chunks = chunk_markdown("validation.md", md, "upstream");
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].doc_title, "Validation");
        assert_eq!(chunks[0].section_heading, "Introduction");
        assert_eq!(chunks[0].anchor, "introduction");
        assert!(chunks[0].content.contains("#[laravel::input]"));
        assert_eq!(chunks[1].section_heading, "Custom Rules");
    }
}
