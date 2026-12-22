//! Shared, bounded capture for Rust `log` records.
//!
//! The collector has no UI dependencies and is safe to use from worker threads.
use log::{Level, LevelFilter, Log, Metadata, Record};
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_ENTRIES: usize = 2_000;
const MAX_LEVEL: LevelFilter = LevelFilter::Debug;

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub timestamp_ms: u128,
    pub level: Level,
    pub target: String,
    pub message: String,
}

struct Collector {
    entries: Mutex<VecDeque<LogEntry>>,
}

impl Collector {
    const fn new() -> Self {
        Self { entries: Mutex::new(VecDeque::new()) }
    }
}

impl Log for Collector {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= Level::Debug
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let entry = LogEntry {
            timestamp_ms,
            level: record.level(),
            target: record.target().to_owned(),
            message: record.args().to_string(),
        };
        if let Ok(mut entries) = self.entries.lock() {
            if entries.len() == MAX_ENTRIES {
                entries.pop_front();
            }
            entries.push_back(entry);
        }
    }

    fn flush(&self) {}
}

static COLLECTOR: Collector = Collector::new();
static INIT: OnceLock<Result<(), &'static str>> = OnceLock::new();

/// Install the shared collector as the process-wide logger. Safe to call more than once.
pub fn init() -> Result<(), &'static str> {
    *INIT.get_or_init(|| {
        log::set_logger(&COLLECTOR).map_err(|_| "a logger was already installed")?;
        log::set_max_level(MAX_LEVEL);
        Ok(())
    })
}

/// Return a point-in-time copy; UI code never holds the logger lock while rendering.
pub fn snapshot() -> Vec<LogEntry> {
    COLLECTOR.entries.lock().map(|entries| entries.iter().cloned().collect()).unwrap_or_default()
}

/// Clear captured entries without changing the process-wide logger.
pub fn clear() {
    if let Ok(mut entries) = COLLECTOR.entries.lock() {
        entries.clear();
    }
}
