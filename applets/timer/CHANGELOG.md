# Changelog

All notable changes to `cosmic-applet-timer` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/). Releases are tagged `timer-v<version>`.

## [0.1.0] - 2026-12-07

### Added

- Countdown timers: preset tiles, a type-in field (`tea 4m`), several timers at once with
  pause, resume, snooze and dismiss.
- Panel ring that empties as the next timer runs out, with the number of running timers
  inside it when there are several.
- Notification (click to dismiss) and an alarm sound, when a timer finishes.
- Timers shared between the panel's processes and kept across restarts.
