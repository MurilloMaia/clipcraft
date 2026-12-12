//! The clock: the time now (which a `--screenshot` run pins) and a date as people read it.

use super::shown_date_seen_at;
use std::time::{SystemTime, UNIX_EPOCH};

/// The time now, in Unix seconds. A `--screenshot` run answers its pinned clock instead
/// (`CLIPCRAFT_NOW`, see `hooks::now`), so check pictures don't change with the clock (#131).
pub fn now_secs() -> u64 {
    if let Some(t) = crate::hooks::now() {
        return t;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A date as people read it in the current language (#38): "Today 20:37", "Yesterday 20:37",
/// then "24 Nov 2026" / "24 de nov. de 2026".
pub fn shown_date(secs: u64) -> String {
    shown_date_seen_at(secs, now_secs())
}
