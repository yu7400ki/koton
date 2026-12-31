//! The work of a layout that several threads do.

use std::num::NonZero;
use std::panic::resume_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// How many threads compose text, and how much of it they compose at a time.
#[derive(Debug, Clone, Copy)]
pub(super) struct Threads {
    pub(super) count: usize,
    /// The text that is composed at a time ends with the paragraph that makes it at least this number of
    /// bytes long. A text that ends before is composed in one thread.
    pub(super) batch_size: usize,
}

impl Threads {
    pub(super) const DEFAULT: Self = Self {
        count: 4,
        batch_size: 64 * 1024,
    };

    /// Returns these threads without the ones that the system cannot run at the same time.
    pub(super) fn available(self) -> Self {
        let available = thread::available_parallelism().map_or(1, NonZero::get);
        Self {
            count: self.count.min(available),
            ..self
        }
    }

    /// Returns the results of `compute` for `items`, in their order. Without another thread, the
    /// current one computes all of them. A panic of `compute` goes on in the current thread.
    pub(super) fn map<T: Sync, R: Send>(
        self,
        items: &[T],
        compute: impl Fn(&T) -> R + Sync,
    ) -> Vec<R> {
        let next = AtomicUsize::new(0);
        let work = || {
            let mut results = Vec::new();
            loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(index) else {
                    return results;
                };
                results.push((index, compute(item)));
            }
        };
        let count = self.count.min(items.len());
        let mut results = thread::scope(|scope| {
            let others: Vec<_> = (1..count)
                .map_while(|_| thread::Builder::new().spawn_scoped(scope, work).ok())
                .collect();
            let mut results = work();
            for other in others {
                results.extend(other.join().unwrap_or_else(|panic| resume_unwind(panic)));
            }
            results
        });
        results.sort_unstable_by_key(|&(index, _)| index);
        results.into_iter().map(|(_, result)| result).collect()
    }
}
