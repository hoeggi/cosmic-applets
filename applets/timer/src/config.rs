// SPDX-License-Identifier: MPL-2.0

use crate::model::Timer;
use cosmic::cosmic_config::{self, CosmicConfigEntry, cosmic_config_derive::CosmicConfigEntry};
use serde::{Deserialize, Serialize};

/// A quick-start tile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub secs: u64,
}

impl Preset {
    fn new(name: &str, minutes: u64) -> Self {
        Self {
            name: name.into(),
            secs: minutes * 60,
        }
    }
}

/// Stored per field as RON under `~/.config/cosmic/<APP_ID>/v1/<field>`.
#[derive(Debug, Clone, CosmicConfigEntry, Eq, PartialEq)]
#[version = 1]
pub struct Config {
    pub presets: Vec<Preset>,
    /// Desktop notification with +1 min and Dismiss when a timer finishes.
    pub notify: bool,
    /// Play a sound when a timer finishes.
    pub sound: bool,
    /// Keep the sound going until the timer is dismissed (else for `ring_secs`).
    pub ring_until_dismissed: bool,
    pub ring_secs: u64,
    /// Sound file, played with pw-play (or paplay).
    pub sound_file: String,
    /// Keep timers across logout and reboot; off clears them when a session starts.
    pub keep_timers: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            presets: vec![
                Preset::new("Tea", 4),
                Preset::new("Eggs", 7),
                Preset::new("Pasta", 11),
                Preset::new("Focus", 25),
                Preset::new("Break", 5),
            ],
            notify: true,
            sound: true,
            ring_until_dismissed: false,
            ring_secs: 60,
            sound_file: "/usr/share/sounds/freedesktop/stereo/alarm-clock-elapsed.oga".into(),
            keep_timers: true,
        }
    }
}

/// The timers, shared by the panel's processes (one per monitor). Stored as state under
/// `~/.local/state/cosmic/<APP_ID>/v1/timers`; every change is written there, and every
/// process picks it up through the state watcher.
#[derive(Debug, Clone, Default, CosmicConfigEntry, Eq, PartialEq)]
#[version = 1]
pub struct Timers {
    pub timers: Vec<Timer>,
}
