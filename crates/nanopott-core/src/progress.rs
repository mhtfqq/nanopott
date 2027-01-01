use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Thread-safe cooperative cancellation handle for long-running operations
/// across tens of thousands of photos.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn reset(&self) {
        self.flag.store(false, Ordering::SeqCst);
    }

    #[inline]
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressUpdate {
    /// Operation identifier: `"scan"`, `"dedup"`, `"burst"`, `"proxy"`, `"pack"`, `"verify"`, `"restore"`
    pub operation: String,
    pub current: usize,
    pub total: usize,
    pub bytes_processed: u64,
    pub bytes_output: u64,
    pub message: String,
    pub done: bool,
    pub cancelled: bool,
}

impl ProgressUpdate {
    pub fn new(
        operation: impl Into<String>,
        current: usize,
        total: usize,
        message: impl Into<String>,
    ) -> Self {
        Self {
            operation: operation.into(),
            current,
            total,
            bytes_processed: 0,
            bytes_output: 0,
            message: message.into(),
            done: false,
            cancelled: false,
        }
    }
}

pub type ProgressCallback<'a> = &'a (dyn Fn(ProgressUpdate) + Send + Sync);

pub fn noop_progress(_update: ProgressUpdate) {}

/// Hundreds of reports per second would only keep the window busy.
const REPORT_INTERVAL: Duration = Duration::from_millis(50);

/// Counts photos that several threads finish and reports them in order, but not too often.
pub(crate) struct PhotoCounter<'a> {
    operation: &'static str,
    total: usize,
    progress: ProgressCallback<'a>,
    /// Finished photos and the time of the last report. The lock keeps the reports in order.
    finished: Mutex<(usize, Instant)>,
}

impl<'a> PhotoCounter<'a> {
    /// Reports 0 of `total` right away.
    pub(crate) fn start(
        operation: &'static str,
        total: usize,
        progress: ProgressCallback<'a>,
    ) -> Self {
        let counter = Self {
            operation,
            total,
            progress,
            finished: Mutex::new((0, Instant::now())),
        };
        counter.report(0);
        counter
    }

    pub(crate) fn one_done(&self) {
        let mut guard = self.finished.lock().unwrap_or_else(|e| e.into_inner());
        let (count, last_report) = &mut *guard;
        *count += 1;
        if *count >= self.total || last_report.elapsed() >= REPORT_INTERVAL {
            *last_report = Instant::now();
            self.report(*count);
        }
    }

    /// For photos that have to be done again in another way.
    pub(crate) fn take_back(&self, photos: usize) {
        let mut guard = self.finished.lock().unwrap_or_else(|e| e.into_inner());
        guard.0 = guard.0.saturating_sub(photos);
    }

    fn report(&self, count: usize) {
        let message = format!("{count}/{} photos", self.total);
        (self.progress)(ProgressUpdate::new(
            self.operation,
            count,
            self.total,
            message,
        ));
    }
}
