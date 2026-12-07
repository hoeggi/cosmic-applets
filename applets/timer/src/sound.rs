// SPDX-License-Identifier: MPL-2.0

//! The alarm sound: a sound file played over and over with PipeWire's `pw-play`
//! (or PulseAudio's `paplay`) until it is stopped or its time is up.

use std::time::Duration;
use tokio::process::Command;
use tokio::task::JoinHandle;

/// Pause between two plays of the file.
const GAP: Duration = Duration::from_millis(400);

/// Plays while it is alive; dropping it stops the sound.
#[derive(Debug)]
pub struct Alarm(JoinHandle<()>);

impl Drop for Alarm {
    fn drop(&mut self) {
        // Aborting drops the running player, which kills it (`kill_on_drop`).
        self.0.abort();
    }
}

/// Starts ringing; `limit` = `None` rings until the returned [`Alarm`] is dropped.
pub fn ring(file: String, limit: Option<Duration>) -> Alarm {
    Alarm(tokio::spawn(async move {
        let ringing = async {
            loop {
                if !play(&file).await {
                    break;
                }
                tokio::time::sleep(GAP).await;
            }
        };
        match limit {
            Some(limit) => {
                let _ = tokio::time::timeout(limit, ringing).await;
            }
            None => ringing.await,
        }
    }))
}

/// Plays the file once; false when no player works.
async fn play(file: &str) -> bool {
    for player in ["pw-play", "paplay"] {
        let status = Command::new(player)
            .arg(file)
            .kill_on_drop(true)
            .status()
            .await;
        match status {
            Ok(status) if status.success() => return true,
            Ok(status) => tracing::warn!(player, %status, file, "cannot play alarm sound"),
            Err(err) => tracing::debug!(player, %err, "sound player not available"),
        }
    }
    tracing::warn!("no working sound player (pw-play, paplay)");
    false
}
