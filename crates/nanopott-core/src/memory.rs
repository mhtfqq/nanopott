//! Keeps the memory for decoded photos below a limit that follows what the computer has free.
//!
//! A JPEG of 8 MB becomes 70 MB of pixels, so decoding one photo on every processor core can use
//! up a small computer. Work that needs much memory asks for it first and waits for its turn.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How much of the free memory may be used.
const SHARE: u64 = 2;
/// Enough for one photo at a time, which always has to be possible.
const MIN_LIMIT: u64 = 192 * 1024 * 1024;
/// Other programs start and stop all the time, but asking the system costs a little.
const REFRESH: Duration = Duration::from_millis(500);
/// A group of files that is read at once gets this part of the limit.
const BATCH_PART: u64 = 4;
const MAX_BATCH_FILES: usize = 48;

static BUDGET: Budget = Budget::new(available_memory);

/// Waits until `bytes` may be used. They are given back when the result is dropped. A thread must
/// not ask again while it holds some: everybody could end up waiting for each other.
pub(crate) fn reserve(bytes: u64) -> Reservation<'static> {
    BUDGET.reserve(bytes)
}

/// For compressing or restoring a JPEG of this size, whose pixels are not counted yet.
pub(crate) fn reserve_for_jpeg(file_bytes: u64) -> Reservation<'static> {
    reserve(file_bytes.saturating_mul(10))
}

/// How many of the next files to read into memory together: at least one.
pub(crate) fn batch_len<T>(files: &[T], bytes: impl Fn(&T) -> u64) -> usize {
    batch_within(files, bytes, BUDGET.limit() / BATCH_PART)
}

fn batch_within<T>(files: &[T], bytes: impl Fn(&T) -> u64, limit: u64) -> usize {
    let mut total = 0u64;
    let fitting = files.iter().take(MAX_BATCH_FILES).take_while(|file| {
        total = total.saturating_add(bytes(file));
        total <= limit
    });
    fitting.count().max(1).min(files.len())
}

struct Budget {
    available: fn() -> u64,
    state: Mutex<State>,
    freed: Condvar,
}

struct State {
    used: u64,
    limit: u64,
    asked: Option<Instant>,
}

pub(crate) struct Reservation<'a> {
    budget: &'a Budget,
    bytes: u64,
}

impl Budget {
    const fn new(available: fn() -> u64) -> Self {
        Self {
            available,
            state: Mutex::new(State {
                used: 0,
                limit: 0,
                asked: None,
            }),
            freed: Condvar::new(),
        }
    }

    fn refresh(&self, state: &mut State) {
        if state.asked.is_none_or(|asked| asked.elapsed() >= REFRESH) {
            // What is in use here is no longer free, but it is part of the share
            let free = (self.available)().saturating_add(state.used);
            state.limit = (free / SHARE).max(MIN_LIMIT);
            state.asked = Some(Instant::now());
        }
    }

    fn limit(&self) -> u64 {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        self.refresh(&mut state);
        state.limit
    }

    fn reserve(&self, bytes: u64) -> Reservation<'_> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            self.refresh(&mut state);
            // A photo that is larger than the limit is still possible, but only alone
            if state.used == 0 || state.used.saturating_add(bytes) <= state.limit {
                state.used = state.used.saturating_add(bytes);
                return Reservation {
                    budget: self,
                    bytes,
                };
            }
            // Wakes up now and then, because the limit can grow as well
            (state, _) = self
                .freed
                .wait_timeout(state, REFRESH)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        let mut state = self
            .budget
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        state.used = state.used.saturating_sub(self.bytes);
        drop(state);
        self.budget.freed.notify_all();
    }
}

fn available_memory() -> u64 {
    /// For a system that does not tell: a small computer of today.
    const UNKNOWN: u64 = 1024 * 1024 * 1024;
    sysinfo::System::new().map_or(UNKNOWN, |mut system| {
        system.refresh_memory();
        system.available_memory()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;

    const MB: u64 = 1024 * 1024;

    #[test]
    fn work_waits_for_memory_and_large_photos_go_alone() {
        static FREE: fn() -> u64 = || 400 * MB;
        let budget = Budget::new(FREE);
        assert_eq!(budget.limit(), 200 * MB);
        let (used, most) = (AtomicU64::new(0), AtomicU64::new(0));
        thread::scope(|scope| {
            for i in 0..16 {
                let (budget, used, most) = (&budget, &used, &most);
                scope.spawn(move || {
                    let bytes = if i == 7 { 900 * MB } else { 70 * MB };
                    let _memory = budget.reserve(bytes);
                    let now = used.fetch_add(bytes, Ordering::SeqCst) + bytes;
                    most.fetch_max(if i == 7 { now - 800 * MB } else { now }, Ordering::SeqCst);
                    thread::sleep(Duration::from_millis(10));
                    used.fetch_sub(bytes, Ordering::SeqCst);
                });
            }
        });
        assert!(most.into_inner() <= 200 * MB);
        assert_eq!(budget.state.lock().unwrap().used, 0);
    }

    #[test]
    fn batches_follow_the_limit_but_always_move_on() {
        let size = |mb: &u64| mb * MB;
        assert_eq!(batch_within(&[10, 10, 10, 10], size, 30 * MB), 3);
        assert_eq!(batch_within(&[90, 10], size, 30 * MB), 1);
        assert_eq!(batch_within(&[1; 500], size, 9000 * MB), MAX_BATCH_FILES);
        assert_eq!(batch_within(&[], size, 30 * MB), 0);
    }

    #[test]
    fn the_system_tells_its_free_memory() {
        assert!(available_memory() > 0);
    }
}
