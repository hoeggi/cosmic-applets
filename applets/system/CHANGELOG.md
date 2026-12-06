# Changelog

All notable changes to `cosmic-applet-system` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/). Releases are tagged `system-v<version>`.

## [Unreleased]

### Added
- Microphone panel icon, next to the volume icon. It shows the default input's level, or that
  it is muted, and scrolling on it changes the microphone volume. Pick it under Panel icons in
  the applet settings; it is on by default.

## [0.4.0] - 2026-12-04

### Added
- The volume, microphone and brightness sliders in the popup respond to the mouse wheel: scroll
  anywhere on a slider's row to change it by 5 % per step, like scrolling on the panel icon
  changes the volume. Before, the sliders only reacted to the wheel with Ctrl held, and only
  after being clicked.

## [0.3.0] - 2026-11-30

### Added
- Keyboard tile: shows the current keyboard layout. Click it to switch to the next layout, or
  open the new Input sources page to pick one of the layouts set in COSMIC Settings. On by
  default; it can be hidden or moved in the applet settings. After installing, reload the panel
  so layout switching works.

## [0.2.0] - 2026-11-22

### Added
- Media rows show covers that players send as a web address, such as Spotify's album art,
  instead of the note icon. Covers are downloaded once and kept in the user's cache.
- When a player sends no cover at all, its row shows the application's icon.

## [0.1.0] - 2026-11-21

### Added
- One panel applet for sound, battery, Bluetooth, network and power, in place of COSMIC's five
  separate applets and built on their code. Licensed GPL-3.0-only for that reason.
- Panel icons for network, VPN, Bluetooth, volume and battery, each optional, with the battery
  percentage. With alerts on, hidden icons appear in red while something needs attention: no
  network, low battery, muted output, a Bluetooth device running low, or a VPN that dropped.
  Scrolling on the icons changes the volume.
- The popup shows the battery with time left and power mode, sliders for volume, microphone and
  brightness, tiles for network, Bluetooth, output, airplane mode and VPN, and one row per
  playing or paused media player with previous, play/pause and next.
- Pages for battery (power modes, an 80% charge limit where the hardware supports it, batteries
  of connected devices), sound (outputs and inputs), network (wired, Wi-Fi with a password
  prompt, VPN) and Bluetooth (paired devices, scanning, pairing with PIN confirmation).
- Buttons for lock, log out, suspend, restart, shut down and COSMIC Settings. Log out, restart
  and shut down ask first, with a 60-second countdown.
- Applet settings, from the popup or by right-clicking the panel icon: the battery header,
  the order of sliders and tiles, media controls, power buttons, panel icons, alerts and the
  shutdown confirmation.
