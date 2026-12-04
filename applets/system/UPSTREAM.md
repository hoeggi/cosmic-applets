# Upstream code in the system applet

The backends of this applet are ported from System76's
[pop-os/cosmic-applets](https://github.com/pop-os/cosmic-applets) at commit
**`cb3ea91`** (2026-11-15), the version the installed COSMIC desktop is built from (moved from
`ecb6b61` on 2026-11-30: none of the ported code differs between the two). The
workspace's libcosmic (`dd108aa`) matches that commit's `Cargo.lock`.

## Layout

- `src/upstream/` holds upstream code, as close to verbatim as possible. Each file names its
  source at the top. Every change is marked with a `// system-applet:` comment.
- `src/adapter/` is ours: it turns upstream's state and events into what our pages show, and our
  UI's commands into upstream calls. The UI only talks to the adapters.

## File mapping

| Upstream (at `cb3ea91`) | Here | How |
|---|---|---|
| `cosmic-applet-audio/src/model.rs` | `src/upstream/audio/model.rs` | Verbatim: nodes named from their active route, unplugged inputs removed, sorted lists, the default device's volume and mute. |
| `cosmic-applet-audio/src/mpris_subscription.rs` | `src/upstream/audio/mpris_subscription.rs` | The MPRIS subscription, with marked additions that report every player. |
| `cosmic-applet-audio/src/lib.rs` | `src/upstream/audio/icons.rs` | `output_icon_name` and `input_icon_name` as free functions. |
| `cosmic-applet-battery/src/backend/mod.rs`, `power_daemon.rs`, `power_profiles.rs` | `src/upstream/battery/` (same names) | Verbatim: power profiles (system76-power, then power-profiles-daemon) and the system76-power charge limit. |
| `cosmic-applet-battery/src/app.rs` | `src/upstream/battery/app.rs` | `update_battery` (icon), `screen_brightness_percent`, `update_display` (brightness icon) and the `SetScreenBrightness` snapping, as free functions. |
| `cosmic-applet-power/src/lib.rs` ("System helpers"), `cosmic_session.rs`, `session_manager.rs` | `src/upstream/power/mod.rs`, `cosmic_session.rs`, `session_manager.rs` | The five helpers (restart, shutdown, suspend, lock, log out) and the two proxies, verbatim. |
| `cosmic-applet-bluetooth/src/bluetooth.rs` | `src/upstream/bluetooth.rs` | Whole file, verbatim: the `bluer` subscription, requests and pairing agent. |
| `cosmic-applet-network/src/app.rs` | `src/upstream/network.rs` | Backend part only: the state types, `snapshot_to_applet`, `network_type`, `wifi_security`, `wifi_icon`, `HwAddress`, `active_conn_hw_address`. The applet struct, UI, task wrappers and secret agent are left out. |
| `cosmic-applet-input-sources/src/wayland.rs` | `src/upstream/input_sources/wayland.rs` | Whole file, verbatim: the keyboard-layout Wayland protocol thread (layout object, active group). |
| `cosmic-applet-input-sources/src/lib.rs` | `src/upstream/input_sources/mod.rs` | The privileged Wayland socket and xkb data from `run`, `ActiveLayout`, `update_xkb`, the `SetActiveLayout` handler and `subscription` (cosmic-comp config, Wayland), as free functions. The applet struct, popup and `localize.rs` are left out. |

Adapters:
- `src/adapter/audio.rs`: upstream's subscription loop and client calls (`set_sink_volume` /
  `set_source_volume` 128 ms after the last slider change, `sink_mute_toggle` /
  `source_mute_toggle`, `set_default`, one wheel step per 192 ms), and our device lists from
  upstream's model. Ours in it: the device icons, which upstream's popup doesn't show, and
  wheel steps on the volume and microphone sliders (upstream's sliders only take the wheel
  with Ctrl held and keyboard focus). The shared 192 ms wheel throttle is in `src/adapter/mod.rs`.
- `src/adapter/media.rs`: one row per player from the `Players` update, upstream's `is_play`
  and title/artist trimming, and upstream's requests (`play`, `pause`, `next`, `previous`,
  `raise`) sent to the player of that row instead of the active one.
- `src/adapter/battery.rs`: upstream's battery handlers (UPower display device through
  `cosmic-settings-upower-subscription`, power profiles, charge limit, brightness through
  `cosmic-settings-daemon-subscription` with upstream's 200 ms send loop while dragging), and
  upstream's icons (`cosmic-applet-battery-…`, installed with the cosmic-applets package). Ours
  in it: the batteries of connected devices and the charging state text, which upstream's
  battery applet doesn't have, and wheel steps on the brightness slider (sent once per step,
  outside the drag loop).
- `src/adapter/bluetooth.rs`: keeps upstream's state, request sender and PIN confirmation, does
  upstream's optimistic status changes on requests, and splits devices into known and nearby
  like upstream's popup. Scanning on the Bluetooth page uses upstream's `set_discovery` and
  `set_tick` (3 s while open, 10 s otherwise), as upstream's popup does.
- `src/adapter/input_sources.rs`: upstream's handlers for the config, connection and Wayland
  events; the Keyboard tile's body switches to the next layout and the Input sources page's rows
  to that layout, both through upstream's `set_group` call. Ours in it: cycling to the next
  layout (upstream's popup only selects one).
- `src/adapter/network.rs`: view model, `nmrs` subscription and commands, the same `nmrs` calls
  as upstream's message handlers.

## Updating

1. Check out the new upstream commit (the installed `cosmic-applets` package's version is in
   `dpkg-query -W cosmic-applets`; the part after the last `~` is the commit).
2. Raise libcosmic in the workspace to that commit's `Cargo.lock` revision (all applets, full
   gate).
3. For each row above, copy the new upstream code over the file in `src/upstream/` (for
   extracted parts, the same items), then re-apply the `system-applet:` changes listed below.
   `git diff` against the previous port shows what upstream changed.
4. Fix the adapters until the quick check passes; update the base commit in this file.

## `system-applet:` changes

`src/upstream/audio/mod.rs`:
- `#[allow(dead_code)]` on `mod model` so `model.rs` stays verbatim.

`src/upstream/audio/mpris_subscription.rs` (upstream reports only the active player; the
active-player logic is untouched):
- `MprisUpdate::Players(Vec<ListedPlayer>)` and `ListedPlayer` (status plus MediaPlayer2
  identity): every player in upstream's order, sent after each `Player` / `Setup` update.
- `State::any_player_metadata_stream`, filled in `update_any_player_state_stream`, and its arm
  in `run`'s `select!`: wakes up when any player's metadata or controls change.
- `State::listed_players`; `MprisPlayer::media_player` loses its `#[allow(dead_code)]`.
- In `mod.rs`: `#[allow(dead_code)]` on the module (the `Player` update isn't read by us).

`src/upstream/audio/icons.rs`:
- Upstream's methods as free functions taking volume and mute; bodies unchanged.

`src/upstream/battery/mod.rs`:
- `#![allow(dead_code, clippy::collapsible_if)]`: our workspace denies warnings.
- `pub mod app;` for the functions extracted from upstream's `app.rs`.

`src/upstream/battery/app.rs`:
- Upstream's methods and handler code as free functions taking the fields they read; bodies
  unchanged.

`src/upstream/power/mod.rs`:
- The helpers are `pub`, and the proxies are imported from `self::` instead of `crate::`.
  Upstream's applet asks cosmic-osd to confirm restart and shut down; our popup asks itself
  (`src/power.rs` decides which actions ask), then calls these helpers.

`src/upstream/bluetooth.rs`:
- `#![allow(dead_code, unreachable_patterns, clippy::collapsible_if, clippy::while_let_loop)]`:
  our workspace denies warnings; the code is unchanged.

`src/upstream/network.rs`:
- `#![allow(dead_code, clippy::unnecessary_sort_by)]`: unused upstream items and a newer clippy
  lint, allowed instead of changing upstream code.
- `AppletSnapshot::wired_devices` (new field) and its value in `snapshot_to_applet`: every
  Ethernet device, also unplugged ones, for our Wired section.
- `snapshot_to_applet`, `wifi_icon`, `wifi_security` made `pub` for the adapter.

`src/upstream/input_sources/mod.rs`:
- `#![allow(clippy::collapsible_if, clippy::let_and_return, clippy::manual_map)]`: our workspace
  denies warnings; upstream's code is unchanged.
- `Event` holds the input-sources parts of upstream's `Message` (`CompConfig`,
  `WaylandConnection`, `Wayland`).
- `privileged_connection` and `all_layouts` are the two halves of upstream's `run`;
  `all_layouts` logs a missing xkb database and returns no layouts instead of ending the applet.
- `ActiveLayout`'s fields are `pub`; `update_xkb` takes the layout list instead of `self`.
- `subscription` leaves out upstream's rectangle tracker.
- `update_xkb`'s `println!` is a `tracing::debug!`.

`src/upstream/input_sources/wayland.rs`:
- Only the header comment is ours.

The desktop file sets `X-HostWaylandDisplay=true`, like upstream's input-sources applet: the
panel then hands over its privileged Wayland socket, which the keyboard-layout protocol needs.
