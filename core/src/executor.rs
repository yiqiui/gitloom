//! Runs git work on a small pool of background threads and hands results back to the UI thread.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

type Job<M> = Box<dyn FnOnce() -> M + Send>;

/// Results are tagged with the generation of the repository state they were computed for, so the
/// UI can drop answers that arrived after the state changed.
pub struct Executor<M: Send + 'static> {
    tx: Sender<(u64, M)>,
    queue: Sender<(u64, Job<M>)>,
    running: Arc<AtomicU64>,
    /// Called on a worker thread whenever a result is ready, so the UI never has to poll.
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl<M: Send + 'static> Executor<M> {
    /// `wake` must be callable from any thread; it should ask the UI thread to run a frame.
    pub fn channel(wake: impl Fn() + Send + Sync + 'static) -> (Self, Receiver<(u64, M)>) {
        let (tx, rx) = mpsc::channel();
        let (queue, jobs) = mpsc::channel::<(u64, Job<M>)>();
        let jobs = Arc::new(Mutex::new(jobs));
        let running = Arc::new(AtomicU64::new(0));
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        // Git commands mostly wait for a child process, so a few threads are enough.
        let workers = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(2, 4));
        for _ in 0..workers {
            let (jobs, tx, running, wake) = (
                Arc::clone(&jobs),
                tx.clone(),
                Arc::clone(&running),
                Arc::clone(&wake),
            );
            std::thread::Builder::new()
                .name("gitloom-git".into())
                .spawn(move || loop {
                    // Holding the lock while waiting hands each job to exactly one worker.
                    let Ok(jobs) = jobs.lock() else { break };
                    let job = jobs.recv();
                    drop(jobs);
                    let Ok((gen, job)) = job else { break };
                    // A panicking job must not leave the UI waiting for its result forever.
                    let msg = catch_unwind(AssertUnwindSafe(job));
                    running.fetch_sub(1, Ordering::Relaxed);
                    if let Ok(msg) = msg {
                        let _ = tx.send((gen, msg));
                    }
                    wake();
                })
                .expect("cannot start a worker thread");
        }
        (
            Executor {
                tx,
                queue,
                running,
                wake,
            },
            rx,
        )
    }

    /// Queues `job`; its result is delivered with the tag `gen`.
    pub fn spawn(&self, gen: u64, job: impl FnOnce() -> M + Send + 'static) {
        self.running.fetch_add(1, Ordering::Relaxed);
        if self.queue.send((gen, Box::new(job))).is_err() {
            self.running.fetch_sub(1, Ordering::Relaxed);
        }
    }

    /// Delivers a message that did not come from a job, e.g. from the file watcher.
    pub fn submit(&self, gen: u64, msg: M) {
        let _ = self.tx.send((gen, msg));
        (self.wake)();
    }

    pub fn running(&self) -> u64 {
        self.running.load(Ordering::Relaxed)
    }
}
