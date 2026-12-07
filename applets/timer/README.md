# COSMIC Timer applet

Countdown timers in the panel. Start one from a preset tile or by typing into the popup's
field (`5m`, `1h30`, `12:30`, `tea 4m`, `pizza 12m30`; a bare number is minutes), run
several at once, pause, snooze or dismiss them.

- **Panel:** the alarm icon while nothing runs. A running timer turns it into a ring that
  empties as the time runs out, with the time left next to it (minutes and seconds in the
  last 10 minutes, whole minutes before). With several timers the number running is shown
  inside the ring, and ring and time belong to the one that finishes next. Paused timers
  don't count. Right-click opens the settings.
- **Finished:** a banner in the popup with +1 min, +5 min and Dismiss, a notification (a
  click dismisses the timer; servers that show buttons also offer +1 min), and a sound
  (`alarm-clock-elapsed` from the freedesktop sound theme, played with `pw-play` or `paplay`)
  for a minute or until dismissed.
- **Presets:** add, reorder and remove them in the settings.

Timers are stored as their end times in `~/.local/state/cosmic/at.hoeggi.CosmicAppletTimer/v1/timers`,
so they keep counting through suspend, a panel restart or a reboot; the applet's processes
on every monitor share them through that file. With *Keep timers across restarts* off, the
first applet process of a login session clears them.

Config lives in `~/.config/cosmic/at.hoeggi.CosmicAppletTimer/v1/` (`presets`, `notify`,
`sound`, `ring_until_dismissed`, `ring_secs`, `sound_file`, `keep_timers`).

## Development

Build, run and package from the repository root (see the [top-level README](../../README.md)):

    make run APPLET=timer
