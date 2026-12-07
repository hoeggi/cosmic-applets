// SPDX-License-Identifier: MPL-2.0

//! Timers, what the panel shows, and the parser for the popup's entry field,
//! independent of the UI. Times are wall-clock milliseconds since the Unix epoch, so
//! a timer stored as its end time keeps running across a suspend, a crashed panel or
//! a restart.

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// Longest timer the entry field accepts.
pub const MAX_SECS: u64 = 100 * 3600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timer {
    pub id: u64,
    /// Empty for an unnamed timer, which is shown by its duration.
    pub name: String,
    /// The duration it was started (or last snoozed) with; the ring shows the part left.
    pub total_ms: i64,
    /// When it finishes, while it runs.
    pub end_ms: i64,
    /// Time left while it is paused.
    pub paused_ms: Option<i64>,
    /// The finish was announced. Only one panel process announces it, and the flag
    /// is shared with the others through the stored state.
    pub notified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Running,
    Paused,
    Finished,
}

impl Timer {
    pub fn new(id: u64, name: String, secs: u64, now: i64) -> Self {
        let total_ms = ms(secs);
        Self {
            id,
            name,
            total_ms,
            end_ms: now + total_ms,
            paused_ms: None,
            notified: false,
        }
    }

    /// Milliseconds left; negative once it has finished.
    pub fn left_ms(&self, now: i64) -> i64 {
        self.paused_ms.unwrap_or(self.end_ms - now)
    }

    pub fn state(&self, now: i64) -> State {
        if self.paused_ms.is_some() {
            State::Paused
        } else if self.end_ms <= now {
            State::Finished
        } else {
            State::Running
        }
    }

    pub fn pause(&mut self, now: i64) {
        if self.state(now) == State::Running {
            self.paused_ms = Some(self.end_ms - now);
        }
    }

    pub fn resume(&mut self, now: i64) {
        if let Some(left) = self.paused_ms.take() {
            self.end_ms = now + left;
        }
    }

    /// Starts it again for `secs`, e.g. to snooze a finished timer.
    pub fn restart(&mut self, secs: u64, now: i64) {
        self.total_ms = ms(secs);
        self.end_ms = now + self.total_ms;
        self.paused_ms = None;
        self.notified = false;
    }

    /// Part of the duration still left, in percent (what the ring shows).
    pub fn percent_left(&self, now: i64) -> u8 {
        if self.total_ms <= 0 {
            return 0;
        }
        let left = self.left_ms(now).clamp(0, self.total_ms);
        // Round up, so a running timer never shows an empty ring.
        ((left * 100 + self.total_ms - 1) / self.total_ms) as u8
    }
}

fn ms(secs: u64) -> i64 {
    i64::try_from(secs.min(MAX_SECS)).unwrap_or(0) * 1000
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// A new timer ID: the current time in microseconds, so IDs made by different panel
/// processes don't collide.
pub fn new_id(timers: &[Timer]) -> u64 {
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_micros()).unwrap_or(u64::MAX));
    let max = timers.iter().map(|t| t.id).max().unwrap_or(0);
    micros.max(max + 1)
}

/// What the panel button shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// No timer running (paused and finished ones don't count).
    Idle,
    /// The ring and time of the timer that finishes next; `count` is the number of
    /// running timers, shown inside the ring when there are several.
    Running {
        count: usize,
        left_ms: i64,
        percent: u8,
    },
}

pub fn panel(timers: &[Timer], now: i64) -> Panel {
    let running = timers.iter().filter(|t| t.state(now) == State::Running);
    let count = running.clone().count();
    running
        .min_by_key(|t| t.end_ms)
        .map_or(Panel::Idle, |next| Panel::Running {
            count,
            left_ms: next.left_ms(now),
            percent: next.percent_left(now),
        })
}

/// Running and paused timers for the list: running ones first, each group by time left.
pub fn active(timers: &[Timer], now: i64) -> Vec<&Timer> {
    let mut list: Vec<&Timer> = timers
        .iter()
        .filter(|t| t.state(now) != State::Finished)
        .collect();
    list.sort_by_key(|t| (t.paused_ms.is_some(), t.left_ms(now), t.id));
    list
}

/// Finished timers, the one that finished first on top.
pub fn finished(timers: &[Timer], now: i64) -> Vec<&Timer> {
    let mut list: Vec<&Timer> = timers
        .iter()
        .filter(|t| t.state(now) == State::Finished)
        .collect();
    list.sort_by_key(|t| (t.end_ms, t.id));
    list
}

/// Hours, minutes and seconds of a duration, rounding up to whole seconds.
pub fn hms(ms: i64) -> (u64, u64, u64) {
    let secs = u64::try_from((ms.max(0) + 999) / 1000).unwrap_or(0);
    (secs / 3600, secs / 60 % 60, secs % 60)
}

/// `m:ss`, or `h:mm:ss` from an hour on.
pub fn clock(ms: i64) -> String {
    match hms(ms) {
        (0, m, s) => format!("{m}:{s:02}"),
        (h, m, s) => format!("{h}:{m:02}:{s:02}"),
    }
}

/// What the entry field asks for: an optional name and a duration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub secs: u64,
}

/// Reads "5m", "1h30", "90s", "12:30", "tea 4m", "pizza 12m30", "1h 30m"; a bare number
/// is minutes. The duration comes last (or first); everything else is the name.
pub fn parse(input: &str) -> Option<Entry> {
    // "2 min" is one duration: attach unit words to the number before them.
    let mut tokens: Vec<String> = Vec::new();
    for token in input.split_whitespace() {
        match tokens.last_mut() {
            Some(prev)
                if unit(&token.to_lowercase()).is_some()
                    && prev.ends_with(|c: char| c.is_ascii_digit()) =>
            {
                prev.push_str(token)
            }
            _ => tokens.push(token.to_owned()),
        }
    }
    let total = |part: &[String]| -> Option<u64> {
        part.iter()
            .map(|t| duration(t))
            .sum::<Option<u64>>()
            .filter(|s| (1..=MAX_SECS).contains(s))
    };
    // The longest run of duration tokens at the end, else at the start.
    for split in 0..tokens.len() {
        if let Some(secs) = total(&tokens[split..]) {
            return Some(Entry {
                name: tokens[..split].join(" "),
                secs,
            });
        }
    }
    for split in (1..tokens.len()).rev() {
        if let Some(secs) = total(&tokens[..split]) {
            return Some(Entry {
                name: tokens[split..].join(" "),
                secs,
            });
        }
    }
    None
}

/// One duration token, in seconds.
fn duration(token: &str) -> Option<u64> {
    let token = token.to_lowercase();
    if token.contains(':') {
        let parts: Vec<u64> = token
            .split(':')
            .map(|p| p.parse().ok().filter(|_| !p.is_empty() && p.len() <= 3))
            .collect::<Option<_>>()?;
        return match parts[..] {
            [m, s] if s < 60 => Some(m * 60 + s),
            [h, m, s] if m < 60 && s < 60 => Some(h * 3600 + m * 60 + s),
            _ => None,
        };
    }

    let mut secs = 0.0;
    let mut last_unit = None::<f64>;
    let mut rest = token.as_str();
    while !rest.is_empty() {
        let digits = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
            .unwrap_or(rest.len());
        if digits == 0 {
            return None;
        }
        let number: f64 = rest[..digits].replace(',', ".").parse().ok()?;
        rest = &rest[digits..];
        let letters = rest
            .find(|c: char| !c.is_alphabetic())
            .unwrap_or(rest.len());
        let unit = match &rest[..letters] {
            // A number without a unit: minutes, or the next smaller unit after one.
            "" => match last_unit {
                None => 60.0,
                Some(u) if u > 1.0 => u / 60.0,
                Some(_) => return None,
            },
            word => unit(word)?,
        };
        rest = &rest[letters..];
        secs += number * unit;
        last_unit = Some(unit);
    }
    let secs = secs.round();
    (secs >= 1.0 && secs <= MAX_SECS as f64).then_some(secs as u64)
}

/// Seconds per unit word.
fn unit(word: &str) -> Option<f64> {
    match word {
        "h" | "hr" | "hrs" | "hour" | "hours" | "std" => Some(3600.0),
        "m" | "min" | "mins" | "minute" | "minutes" => Some(60.0),
        "s" | "sec" | "secs" | "second" | "seconds" => Some(1.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, secs: u64) -> Option<Entry> {
        Some(Entry {
            name: name.into(),
            secs,
        })
    }

    #[test]
    fn parses_durations() {
        assert_eq!(parse("5"), entry("", 300));
        assert_eq!(parse("5m"), entry("", 300));
        assert_eq!(parse("90s"), entry("", 90));
        assert_eq!(parse("1h30"), entry("", 5400));
        assert_eq!(parse("1h 30m"), entry("", 5400));
        assert_eq!(parse("1.5h"), entry("", 5400));
        assert_eq!(parse("12:30"), entry("", 750));
        assert_eq!(parse("1:00:05"), entry("", 3605));
        assert_eq!(parse("2 min"), entry("", 120));
        assert_eq!(parse("1 h 30 min"), entry("", 5400));
        assert_eq!(parse("eggs 7 min"), entry("eggs", 420));
    }

    #[test]
    fn parses_names() {
        assert_eq!(parse("tea 4m"), entry("tea", 240));
        assert_eq!(parse("pizza 12m30"), entry("pizza", 750));
        assert_eq!(parse("Pizza Margherita 12"), entry("Pizza Margherita", 720));
        assert_eq!(parse("10m laundry"), entry("laundry", 600));
        assert_eq!(parse("  tea   4m "), entry("tea", 240));
    }

    #[test]
    fn rejects_garbage() {
        for input in [
            "", "tea", "0", "0m", "5x", "m5", "1:75", "200h", "12s5", "min",
        ] {
            assert_eq!(parse(input), None, "{input}");
        }
    }

    #[test]
    fn pause_resume_restart() {
        let mut t = Timer::new(1, "tea".into(), 240, 0);
        assert_eq!(t.state(1000), State::Running);
        t.pause(60_000);
        assert_eq!(t.state(500_000), State::Paused);
        assert_eq!(t.left_ms(500_000), 180_000);
        t.resume(500_000);
        assert_eq!(t.end_ms, 680_000);
        assert_eq!(t.state(680_000), State::Finished);
        t.notified = true;
        t.restart(60, 700_000);
        assert_eq!((t.end_ms, t.total_ms, t.notified), (760_000, 60_000, false));
    }

    #[test]
    fn percent_rounds_up() {
        let t = Timer::new(1, String::new(), 100, 0);
        assert_eq!(t.percent_left(0), 100);
        assert_eq!(t.percent_left(99_990), 1);
        assert_eq!(t.percent_left(100_000), 0);
        assert_eq!(t.percent_left(25_000), 75);
    }

    #[test]
    fn panel_follows_next_running_timer() {
        let now = 0;
        let mut paused = Timer::new(3, "laundry".into(), 30, now);
        paused.pause(now);
        let timers = vec![
            Timer::new(1, "pasta".into(), 660, now),
            Timer::new(2, "tea".into(), 240, now),
            paused,
        ];
        assert_eq!(
            panel(&timers, 60_000),
            Panel::Running {
                count: 2,
                left_ms: 180_000,
                percent: 75
            }
        );
        // Tea and the paused one don't count once Tea has finished.
        assert!(matches!(
            panel(&timers, 300_000),
            Panel::Running { count: 1, .. }
        ));
        assert_eq!(panel(&timers[2..], now), Panel::Idle);
    }

    #[test]
    fn list_order() {
        let mut paused = Timer::new(3, String::new(), 10, 0);
        paused.pause(0);
        let timers = vec![
            Timer::new(1, String::new(), 600, 0),
            paused,
            Timer::new(2, String::new(), 60, 0),
            Timer::new(4, String::new(), 1, 0),
        ];
        let ids: Vec<u64> = active(&timers, 5_000).iter().map(|t| t.id).collect();
        assert_eq!(ids, [2, 1, 3]);
        let ids: Vec<u64> = finished(&timers, 5_000).iter().map(|t| t.id).collect();
        assert_eq!(ids, [4]);
    }

    #[test]
    fn clock_format() {
        assert_eq!(clock(521_000), "8:41");
        assert_eq!(clock(520_001), "8:41");
        assert_eq!(clock(3_605_000), "1:00:05");
        assert_eq!(clock(-5), "0:00");
    }
}
