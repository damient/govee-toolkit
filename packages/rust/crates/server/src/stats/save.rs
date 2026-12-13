//! The writes of `stats.json`. Studio posts one event per view, focus or
//! error, so a post marks the queue dirty and one write follows after
//! [`DELAY`]. [`flush`] writes a dirty queue before the process exits.

use std::io;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use super::Stats;
use crate::storage;
use crate::sync::lock;

/// The wait between a post and the write that keeps its events.
pub(super) const DELAY: Duration = Duration::from_secs(5);

/// The statistics of each server of the process, for [`flush`].
static OPEN: Mutex<Vec<Weak<Stats>>> = Mutex::new(Vec::new());

pub(super) fn register(stats: &Arc<Stats>) {
    let mut open = lock(&OPEN);
    open.retain(|stats| stats.strong_count() > 0);
    open.push(Arc::downgrade(stats));
}

/// Writes the statistics that wait in memory. Call it after the server
/// stops and before the process exits. It blocks on the disk, and a failed
/// write stays silent.
pub fn flush() {
    let open: Vec<Arc<Stats>> = lock(&OPEN).iter().filter_map(Weak::upgrade).collect();
    for stats in open {
        if stats.dirty.load(Ordering::Acquire)
            && let Err(error) = stats.write()
        {
            tracing::debug!("stats: write failed: {error}");
        }
    }
}

impl Stats {
    /// Marks the queue dirty, and starts a write after [`DELAY`] when no
    /// write waits.
    pub(super) fn later(self: &Arc<Self>) {
        self.dirty.store(true, Ordering::Release);
        if self.path.is_none() || self.scheduled.swap(true, Ordering::AcqRel) {
            return;
        }
        let stats = Arc::clone(self);
        tokio::spawn(async move {
            tokio::time::sleep(DELAY).await;
            stats.scheduled.store(false, Ordering::Release);
            if stats.dirty.load(Ordering::Acquire) {
                stats.save().await;
            }
        });
    }

    /// Writes the queue, or deletes the file of an empty queue. A failed
    /// write keeps the queue in memory, and dirty.
    pub(super) async fn save(self: &Arc<Self>) {
        if self.path.is_none() {
            return;
        }
        let stats = Arc::clone(self);
        if let Err(error) = storage::blocking(move || stats.write()).await {
            tracing::debug!("stats: write failed: {error}");
        }
    }

    fn write(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        // Two writes of the file go in order. An event that arrives after
        // the clear marks the queue dirty again.
        let _order = lock(&self.writing);
        self.dirty.store(false, Ordering::Release);
        let text = {
            let queue = self.queue();
            (!queue.is_empty()).then(|| queue.text())
        };
        storage::put(path, text.as_deref(), true, false)
            .inspect_err(|_| self.dirty.store(true, Ordering::Release))
    }
}
