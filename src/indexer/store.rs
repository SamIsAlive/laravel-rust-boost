//! SQLite FTS5 (BM25) search index for Laravel for Rust documentation.
//!
//! Uses WAL mode so the background daemon can atomically refresh the index while
//! concurrent Codex MCP sessions query it without lock contention.

use crate::constants::MAX_SEARCH_LIMIT;
use crate::error::BoostResult;
use crate::types::{DocChunk, DocSummary, SearchHit};
use rusqlite::{Connection, params};
use std::fs;
use std::path::Path;

pub struct IndexStore {
    conn: Connection,
}

impl IndexStore {
    pub fn open(db_path: &Path) -> BoostResult<Self> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;
        let store = Self { conn };
        store.ensure_schema()?;
        Ok(store)
    }

    fn ensure_schema(&self) -> BoostResult<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS doc_chunks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source_scope TEXT NOT NULL,
                file_name TEXT NOT NULL,
                doc_title TEXT NOT NULL,
                section_heading TEXT NOT NULL,
                anchor TEXT NOT NULL,
                content TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_doc_chunks_scope_file
                ON doc_chunks(source_scope, file_name);

            CREATE VIRTUAL TABLE IF NOT EXISTS doc_chunks_fts USING fts5(
                file_name,
                doc_title,
                section_heading,
                content,
                content='doc_chunks',
                content_rowid='id',
                tokenize='porter unicode61'
            );

            CREATE TRIGGER IF NOT EXISTS doc_chunks_ai AFTER INSERT ON doc_chunks BEGIN
                INSERT INTO doc_chunks_fts(rowid, file_name, doc_title, section_heading, content)
                VALUES (new.id, new.file_name, new.doc_title, new.section_heading, new.content);
            END;

            CREATE TRIGGER IF NOT EXISTS doc_chunks_ad AFTER DELETE ON doc_chunks BEGIN
                INSERT INTO doc_chunks_fts(doc_chunks_fts, rowid, file_name, doc_title, section_heading, content)
                VALUES('delete', old.id, old.file_name, old.doc_title, old.section_heading, old.content);
            END;
            "#,
        )?;
        Ok(())
    }

    /// Atomically replace all indexed chunks for `source_scope` inside one transaction.
    pub fn replace_scope(&mut self, source_scope: &str, chunks: &[DocChunk]) -> BoostResult<usize> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM doc_chunks WHERE source_scope = ?1",
            params![source_scope],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO doc_chunks (source_scope, file_name, doc_title, section_heading, anchor, content)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for chunk in chunks {
                stmt.execute(params![
                    source_scope,
                    chunk.file_name,
                    chunk.doc_title,
                    chunk.section_heading,
                    chunk.anchor,
                    chunk.content
                ])?;
            }
        }
        tx.commit()?;
        Ok(chunks.len())
    }

    /// Execute a BM25-ranked full-text search with optional topic/file filter.
    pub fn search(
        &self,
        raw_query: &str,
        source_scope: Option<&str>,
        file_filter: Option<&str>,
        limit: usize,
    ) -> BoostResult<Vec<SearchHit>> {
        let fts_query = sanitize_fts_query(raw_query);
        if fts_query.is_empty() {
            return Ok(Vec::new());
        }
        let capped_limit = limit.clamp(1, MAX_SEARCH_LIMIT) as i64;
        let normalized_file = file_filter.map(|f| {
            if f.ends_with(".md") {
                f.to_string()
            } else {
                format!("{f}.md")
            }
        });

        let mut stmt = self.conn.prepare(
            r#"
            SELECT
                c.file_name,
                c.doc_title,
                c.section_heading,
                c.anchor,
                snippet(doc_chunks_fts, 3, '»', '«', ' … ', 36) AS snip,
                bm25(doc_chunks_fts, 2.0, 4.0, 3.0, 1.0) AS score,
                c.source_scope
            FROM doc_chunks_fts
            JOIN doc_chunks c ON c.id = doc_chunks_fts.rowid
            WHERE doc_chunks_fts MATCH ?1
              AND (?2 IS NULL OR c.source_scope = ?2)
              AND (?3 IS NULL OR c.file_name = ?3)
            ORDER BY score ASC
            LIMIT ?4
            "#,
        )?;

        let rows = stmt.query_map(
            params![fts_query, source_scope, normalized_file, capped_limit],
            |row| {
                Ok(SearchHit {
                    file_name: row.get(0)?,
                    doc_title: row.get(1)?,
                    section_heading: row.get(2)?,
                    anchor: row.get(3)?,
                    snippet: row.get(4)?,
                    score: row.get(5)?,
                    source_scope: row.get(6)?,
                })
            },
        )?;

        let mut hits = Vec::new();
        for row in rows {
            hits.push(row?);
        }
        Ok(hits)
    }

    /// List all indexed documents with section counts.
    pub fn list_docs(&self, source_scope: Option<&str>) -> BoostResult<Vec<DocSummary>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT file_name, doc_title, COUNT(*) AS sections, source_scope
            FROM doc_chunks
            WHERE (?1 IS NULL OR source_scope = ?1)
            GROUP BY source_scope, file_name
            ORDER BY file_name ASC
            "#,
        )?;

        let rows = stmt.query_map(params![source_scope], |row| {
            Ok(DocSummary {
                file_name: row.get(0)?,
                doc_title: row.get(1)?,
                section_count: row.get::<_, i64>(2)? as usize,
                source_scope: row.get(3)?,
            })
        })?;

        let mut docs = Vec::new();
        for row in rows {
            docs.push(row?);
        }
        Ok(docs)
    }

    pub fn count_chunks(&self, source_scope: Option<&str>) -> BoostResult<usize> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM doc_chunks WHERE (?1 IS NULL OR source_scope = ?1)",
            params![source_scope],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }
}

/// Convert arbitrary developer queries (including Rust macros like `#[laravel::input]`
/// or `route!`) into a safe FTS5 query string that never triggers syntax errors.
pub fn sanitize_fts_query(raw: &str) -> String {
    let tokens: Vec<String> = raw
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map(str::trim)
        .filter(|t| t.len() >= 2)
        .map(|t| format!("\"{}\"", t.replace('"', "")))
        .collect();

    if tokens.is_empty() {
        return String::new();
    }
    // Use OR when many terms are passed so natural-language queries stay forgiving,
    // while BM25 naturally ranks documents matching ALL terms highest.
    if tokens.len() <= 3 {
        tokens.join(" AND ")
    } else {
        tokens.join(" OR ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::indexer::markdown::chunk_markdown;
    use tempfile::tempdir;

    #[test]
    fn fts5_indexes_and_searches_rust_macros_safely() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("index.sqlite");
        let mut store = IndexStore::open(&db).unwrap();

        let chunks = chunk_markdown(
            "validation.md",
            "# Validation\n\n## Form Structs\n\nAnnotate with `#[laravel::input]` and `#[validate(email)]`.\n",
            "upstream",
        );
        let inserted = store.replace_scope("upstream", &chunks).unwrap();
        assert_eq!(inserted, 1);

        let hits = store
            .search("#[laravel::input] validate", Some("upstream"), None, 5)
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].file_name, "validation.md");
    }
}
