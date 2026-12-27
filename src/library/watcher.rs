//! Recursive library watcher.
//!
//! Wraps `notify` and turns a burst of filesystem events into one "library
//! changed" signal, so a batch copy of 40 files triggers one incremental
//! rescan instead of forty. The signal channel is Tokio-side; the app drains
//! it from its existing timer tick.
//!
//! The watcher value must stay alive for as long as watching is wanted.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use notify::{RecursiveMode, Watcher};

/// How long the filesystem must be quiet before we declare the batch done.
const QUIET_MS: u64 = 750;

/// Suppress watcher-triggered rescans for a short window after our own
/// library writes (liked-tag updates, etc.). Value is an epoch-ms deadline.
static SUPPRESS_UNTIL_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Call before/after Omatunes writes files inside watched library roots.
pub fn suppress_for(secs: u64) {
    let until = now_ms().saturating_add(secs.saturating_mul(1000));
    let mut cur = SUPPRESS_UNTIL_MS.load(Ordering::Relaxed);
    while until > cur {
        match SUPPRESS_UNTIL_MS.compare_exchange_weak(
            cur,
            until,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => break,
            Err(v) => cur = v,
        }
    }
}

pub fn is_suppressed() -> bool {
    now_ms() < SUPPRESS_UNTIL_MS.load(Ordering::Relaxed)
}

pub struct LibraryWatcher {
    _watcher: notify::RecommendedWatcher,
}

impl LibraryWatcher {
    /// Watch every root recursively. Returns `None` when no backend is
    /// available or no root exists yet.
    pub fn spawn(roots: Vec<PathBuf>, tx: tokio::sync::mpsc::UnboundedSender<()>) -> Option<Self> {
        let (raw_tx, raw_rx) = std::sync::mpsc::channel::<()>();

        let mut watcher =
            notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                let Ok(event) = result else {
                    return;
                };
                let interesting = matches!(
                    event.kind,
                    notify::EventKind::Create(_)
                        | notify::EventKind::Remove(_)
                        | notify::EventKind::Modify(_)
                );
                if !interesting || event.paths.is_empty() {
                    return;
                }
                // Ignore our own atomic-write temp files (e.g. song.tmp.flac)
                // and hidden dotfiles to avoid self-triggered rescan loops.
                let dominated_by_noise = event.paths.iter().all(|p| {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    if name.starts_with('.') {
                        return true;
                    }
                    // write_like_status_atomic uses `<stem>.tmp.<ext>`
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                        if stem.ends_with(".tmp") {
                            return true;
                        }
                    }
                    false
                });
                if dominated_by_noise {
                    return;
                }
                // Don't drop suppressed events here: the app-side cooldown defers
                // them via pending_watch_rescan so real external changes aren't lost.
                let _ = raw_tx.send(());
            })
            .ok()?;

        let mut watched = 0;
        for root in &roots {
            if root.is_dir() && watcher.watch(root, RecursiveMode::Recursive).is_ok() {
                watched += 1;
            }
        }
        if watched == 0 {
            return None;
        }

        std::thread::spawn(move || {
            while raw_rx.recv().is_ok() {
                while raw_rx.recv_timeout(Duration::from_millis(QUIET_MS)).is_ok() {}
                // Always forward the debounced signal; app-side logic decides
                // whether to scan now or defer (keeps real external changes).
                if tx.send(()).is_err() {
                    break;
                }
            }
        });

        Some(LibraryWatcher { _watcher: watcher })
    }
}
