//! Structured request/response logging.
//!
//! One JSON object per line, so log shippers need no parsing rules. Clients
//! always receive `{"message": ...}`
//! on failure and never a stack trace or exception class name.

use std::time::Instant;

use tracing_subscriber::EnvFilter;

/// Install the global JSON logger. Safe to call more than once; later calls are
/// ignored rather than panicking on a double-global-init.
pub fn configure_logging(level: &str) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(level.to_ascii_uppercase()));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .json()
        .with_target(false)
        .with_current_span(false)
        .with_span_list(false)
        .try_init();
}

/// A unique id for one request, used to correlate the access log line.
pub fn new_request_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Wall-clock stopwatch measuring milliseconds.
pub struct Timer {
    started: Instant,
    pub elapsed_ms: f64,
}

impl Timer {
    pub fn new() -> Self {
        Timer {
            started: Instant::now(),
            elapsed_ms: 0.0,
        }
    }

    pub fn stop(&mut self) {
        let ms = self.started.elapsed().as_secs_f64() * 1000.0;
        self.elapsed_ms = (ms * 100.0).round() / 100.0;
    }
}

impl Default for Timer {
    fn default() -> Self {
        Timer::new()
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        if self.elapsed_ms == 0.0 {
            self.stop();
        }
    }
}
