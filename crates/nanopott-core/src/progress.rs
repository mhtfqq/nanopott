use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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
