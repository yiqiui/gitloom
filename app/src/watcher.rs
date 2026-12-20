//! Refreshes the UI when the repository changes on disk, so nothing has to be polled.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};

pub struct RepoWatcher {
    _watcher: RecommendedWatcher,
    _thread: JoinHandle<()>,
}

impl RepoWatcher {
    /// Watches the work tree and the git directory; calls `changed` once each burst of events
    /// has settled. `None` when the platform cannot watch these paths (the UI then polls).
    pub fn start(root: &Path, git_dir: &Path, changed: impl Fn() + Send + 'static) -> Option<Self> {
        let (tx, rx) = mpsc::channel();
        let mut watcher = notify::recommended_watcher(tx).ok()?;
        watcher.watch(root, RecursiveMode::Recursive).ok()?;
        // In a linked work tree the git directory is not below the work tree.
        if !git_dir.starts_with(root) {
            watcher.watch(git_dir, RecursiveMode::Recursive).ok()?;
        }
        let objects: PathBuf = git_dir.join("objects");
        let thread = std::thread::Builder::new()
            .name("gitloom-watch".into())
            .spawn(move || loop {
                let Ok(first) = rx.recv() else {
                    break;
                };
                let mut relevant = first.map(|e| is_relevant(&e, &objects)).unwrap_or(true);
                // Let the burst settle: 200 ms of silence, two seconds at the most, so that
                // saving a file or a checkout produces one refresh instead of dozens.
                let deadline = Instant::now() + Duration::from_millis(2000);
                while Instant::now() < deadline {
                    match rx.recv_timeout(Duration::from_millis(200)) {
                        Ok(Ok(e)) => relevant |= is_relevant(&e, &objects),
                        Ok(Err(_)) => relevant = true,
                        Err(mpsc::RecvTimeoutError::Timeout) => break,
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
                if relevant {
                    changed();
                }
            })
            .ok()?;
        Some(Self {
            _watcher: watcher,
            _thread: thread,
        })
    }
}

/// Pack files come and go with every fetch; nothing shown depends on them.
fn is_relevant(event: &notify::Event, objects: &Path) -> bool {
    !event.paths.iter().all(|p| p.starts_with(objects))
}
