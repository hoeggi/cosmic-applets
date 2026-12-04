// SPDX-License-Identifier: GPL-3.0-only

//! Our side of the upstream ports: each module turns the state and events of the code in
//! `crate::upstream` into what our pages show, and our UI's commands into upstream calls. When
//! upstream changes, only these modules should need adjusting. See `UPSTREAM.md`.

pub mod audio;
pub mod battery;
pub mod bluetooth;
pub mod input_sources;
pub mod media;
pub mod network;

use std::time::{Duration, Instant};

/// Upstream's audio applet applies at most one wheel step per this interval; we use it for
/// every wheel: the panel icon and the popup's sliders.
const WHEEL_INTERVAL: Duration = Duration::from_millis(192);

/// True when a wheel step may go out now (at most one per [`WHEEL_INTERVAL`]); records it.
pub fn wheel_due(last: &mut Option<Instant>, now: Instant) -> bool {
    if last.is_some_and(|last| now.duration_since(last) < WHEEL_INTERVAL) {
        return false;
    }
    *last = Some(now);
    true
}
