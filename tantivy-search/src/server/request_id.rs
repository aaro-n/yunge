//! Process-local correlation IDs for the HTTP shell.
//!
//! A UUID/ULID implementation can replace this without changing the error
//! envelope or the public contract.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Returns a short, process-local correlation ID.
pub fn next_request_id() -> String {
    let sequence = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    format!("req-{millis:x}-{sequence:08x}")
}
