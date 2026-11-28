# Ported code in the overview applet

All of it is GPL-3.0-only, which is why this crate is too (see `docs/LICENSING.md`).

## Sources

| Source | Base |
|---|---|
| System76 [pop-os/cosmic-applets](https://github.com/pop-os/cosmic-applets) | **`cb3ea91`** (2026-11-15), the installed `cosmic-applets 1.11.0~1795208846~24.04~cb3ea91`. Its `Cargo.lock` pins libcosmic `dd108aa` and cosmic-protocols `c0cff4d`, the same as this workspace. |
| [lethevimlet/cosmic-applets](https://github.com/lethevimlet/cosmic-applets) (hot corner applet) | **`83ec86c`** (2026-08-30) |

## Layout

- `src/upstream/` holds the ported code, as close to verbatim as possible. Each file names its
  source at the top. Every change is marked with an `// overview-applet:` comment. File-level
  `#![allow(...)]` lines keep clippy quiet about upstream's style instead of rewriting it.
- `src/adapter/windows.rs` is ours: the window list and the fullscreen check from upstream's
  toplevel updates. The UI only talks to it.
- Everything else is ours: config, panel layout check, overview D-Bus calls, UI.

## File mapping

| Source | Here | How |
|---|---|---|
| `cosmic-panel-button/src/lib.rs` (`icon_button_from_handle`, `view`, the desktop lookup in `run`) and `src/config.rs` (`Override`) | `src/upstream/panel_button.rs` | Free functions instead of methods. The presentation override comes from our config, the left click is our action, a `wrap` closure adds our `mouse_area`. Lookup returns `None` instead of panicking (only its name is used; the icon is ours). `exec` dropped. |
| `cosmic-app-list/src/wayland_handler.rs` | `src/upstream/wayland_handler.rs` | Output, workspace and toplevel tracking, toplevel requests (activate, minimize, close). Screencopy and activation tokens left out. cctk through `cosmic::cctk`. |
| `cosmic-app-list/src/wayland_subscription.rs` | `src/upstream/wayland_subscription.rs` | The subscription and its types, without `WaylandImage`, `ActivationToken`, `TokenRequest` and `Screencopy`. |
| lethevimlet `cosmic-applet-hot-corner/src/corner.rs` | `src/upstream/corner.rs` | See below. |
| lethevimlet `cosmic-applet-hot-corner/src/main.rs` (the `Workspaces` proxy) | `src/overview.rs` | The proxy only, with `Hide` and the `Shown` / `Hidden` signals added. The rest of that file is ours. |

### `corner.rs` changes

- One corner on the output named `COSMIC_PANEL_OUTPUT` instead of every output. With the panel
  on all displays there is one applet instance per display, so every display gets exactly one
  corner. Outputs are bound with version 4 for their `name` event.
- The corner follows the panel (`Corner`): top-left for top and left panels, bottom-left for
  bottom panels, top-right for right panels.
- `Control`: `paused` swallows triggers (a fullscreen window is shown on this output); `stop` ends
  the thread, dropping the connection and with it the surface.
- `blocking_dispatch` replaced by a poll with a 250 ms timeout, so `stop` is seen.
- Optional hold time (`Control::delay_ms`, read on every enter): the trigger fires only if the
  pointer is still in the corner after it; `Leave` cancels. The poll wakes up in time for it.
- `subscription(Params)`: a new generation starts a new monitor.

Kept as is: the 4 px transparent overlay surface, `exclusive_zone(-1)`, no keyboard input, the
1 s startup grace and the 400 ms cooldown.

## Updating

1. Check the installed version: `dpkg-query -W cosmic-applets` (the part after the last `~` is
   the commit).
2. If its `Cargo.lock` pins a different libcosmic, raise the workspace's first (all applets,
   full gate).
3. Copy the new upstream code over the files above, re-apply the `overview-applet:` changes
   (`git diff` against the previous port shows what upstream changed), fix `src/adapter/` until
   the quick check passes, and update the base commits here.
