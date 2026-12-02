//! Atomic JSON persistence for daemon and sync metadata.

use crate::error::BoostResult;
use crate::types::SyncState;
use std::fs;
use std::path::Path;

/// Load existing sync state, or return a clean default if not initialized yet.
pub fn load_state(path: &Path) -> BoostResult<SyncState> {
    if !path.is_file() {
        return Ok(SyncState::default());
    }
    let raw = fs::read_to_string(path)?;
    let state: SyncState = serde_json::from_str(&raw)?;
    Ok(state)
}

/// Atomically persist sync state via write-to-temp + rename so readers (like MCP)
/// never observe truncated JSON.
pub fn save_state(path: &Path, state: &SyncState) -> BoostResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = path.with_extension("json.tmp");
    let serialized = serde_json::to_string_pretty(state)?;
    fs::write(&tmp_path, serialized)?;
    fs::rename(&tmp_path, path)?;
    Ok(())
}
