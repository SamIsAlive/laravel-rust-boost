//! Always-on Rust background sync daemon.
//!
//! Runs continuously under `systemd --user` (or directly via `laravel-rust-boost daemon`),
//! polling upstream `laravel/rust` and `laravel/rust-framework` with conditional ETags,
//! updating local docs/skills + `$CODEX_HOME` mirrors, and atomically rebuilding the
//! SQLite FTS5 index whenever upstream changes.

use crate::config::AppConfig;
use crate::error::BoostResult;
use crate::sync::pipeline::{record_sync_failure, run_sync};
use chrono::Utc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

pub fn run_daemon(config: &AppConfig, force_initial: bool) -> BoostResult<()> {
    let running = Arc::new(AtomicBool::new(true));
    let signal_flag = Arc::clone(&running);

    let _ = ctrlc::set_handler(move || {
        signal_flag.store(false, Ordering::SeqCst);
    });

    eprintln!(
        "[{}] [laravel-rust-boost:daemon] starting (branch={}, poll_interval={}s, data_dir={})",
        Utc::now().to_rfc3339(),
        config.upstream_branch,
        config.poll_interval_secs,
        config.data_dir.display()
    );

    let mut consecutive_failures: u32 = 0;
    let mut first_cycle = true;

    while running.load(Ordering::SeqCst) {
        let force = first_cycle && force_initial;
        first_cycle = false;

        match run_sync(config, force) {
            Ok(report) => {
                consecutive_failures = 0;
                eprintln!(
                    "[{}] [laravel-rust-boost:daemon] sync ok (changed={}, docs={}, chunks={}, skills={}, crate={})",
                    Utc::now().to_rfc3339(),
                    report.changed,
                    report.docs_count,
                    report.indexed_chunks,
                    report.skills_count,
                    report.latest_crate_version.as_deref().unwrap_or("unknown"),
                );
            }
            Err(err) => {
                consecutive_failures = consecutive_failures.saturating_add(1);
                let msg = err.to_string();
                record_sync_failure(config, &msg);
                eprintln!(
                    "[{}] [laravel-rust-boost:daemon] sync error (attempt {}): {}",
                    Utc::now().to_rfc3339(),
                    consecutive_failures,
                    msg
                );
            }
        }

        let sleep_secs = compute_sleep_secs(
            config.poll_interval_secs,
            config.max_backoff_secs,
            consecutive_failures,
        );
        sleep_interruptible(&running, sleep_secs);
    }

    eprintln!(
        "[{}] [laravel-rust-boost:daemon] shutdown signal received; exiting cleanly",
        Utc::now().to_rfc3339()
    );
    Ok(())
}

/// Compute next poll delay with bounded exponential backoff on transient failures.
pub fn compute_sleep_secs(base_secs: u64, max_backoff_secs: u64, consecutive_failures: u32) -> u64 {
    if consecutive_failures == 0 {
        return base_secs;
    }
    let exp = consecutive_failures.saturating_sub(1).min(6);
    let factor = 1u64 << exp;
    base_secs.saturating_mul(factor).min(max_backoff_secs)
}

fn sleep_interruptible(running: &AtomicBool, total_secs: u64) {
    let mut remaining = total_secs;
    while remaining > 0 && running.load(Ordering::SeqCst) {
        let step = remaining.min(1);
        thread::sleep(Duration::from_secs(step));
        remaining -= step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_is_bounded() {
        assert_eq!(compute_sleep_secs(300, 3600, 0), 300);
        assert_eq!(compute_sleep_secs(300, 3600, 1), 300);
        assert_eq!(compute_sleep_secs(300, 3600, 2), 600);
        assert_eq!(compute_sleep_secs(300, 3600, 5), 3600);
    }
}
