# Plan: Overview applet (workspaces button + hot corner + window list)

A replacement for COSMIC's stock **Workspaces Button** (see `docs/STOCK-PANEL-BUTTONS.md`)
that does three things:

1. Opens the workspaces overview, with a text/icon toggle in the applet settings.
2. Adds a GNOME-style **hot corner**, which can be turned on or off and can be limited to the case where
   the applet really sits in the screen corner.
3. Shows a **list of open windows** in a popup.

Every trigger (left, right and middle click, plus the hot corner) is mapped to an action in the
settings, so e.g. "click → window list, right-click → settings, only the hot corner opens the
overview" is possible.

Tested against: COSMIC 1.11.0 (Pop!_OS 24.04), installed `cosmic-applets`
`1.11.0~1795208846~24.04~cb3ea91`.

## Names

| | |
|---|---|
| Crate / dir | `applets/overview` |
| Binary | `cosmic-applet-overview` |
| APP_ID | `at.hoeggi.CosmicAppletOverview` |
| License | **GPL-3.0-only** (ports System76 and third-party GPL code, see [Sources](#sources-to-port)) |
| Branch | `overview`, local, created from `main` |

The name is open. Avoid anything with `workspaces` in the APP_ID, because System76 already uses
`com.system76.CosmicAppletWorkspaces` for the workspace switcher.

## Facts already established

| Question | Answer | How we know |
|---|---|---|
| Can an applet own a screen corner? | Yes. Set `X-HostWaylandDisplay=true` in the desktop file; the panel then passes the real `WAYLAND_DISPLAY` and the applet opens a **second Wayland connection** in its own thread with an overlay-layer layer-shell surface. | lethevimlet's `corner.rs` does exactly this (on COSMIC 1.7). System76's `CosmicAppList`, `Minimize`, `Workspaces` and `Time` applets use the same desktop key. The stock button's process environment has both `WAYLAND_SOCKET` (the panel proxy) and `WAYLAND_DISPLAY=wayland-1`. |
| How to open/close the overview | D-Bus `com.system76.CosmicWorkspaces` at `/com/system76/CosmicWorkspaces`: methods **`Show`**, **`Hide`**, signals **`Shown`**, **`Hidden`**. Toggle = track the signals, call `Hide` if shown, else `Show`. | `busctl --user introspect` on 1.11. Don't spawn `cosmic-workspaces`: that causes duplicate processes that never exit (cosmic-epoch#667). |
| App Library | Only `org.freedesktop.Application` (`Activate`) on `com.system76.CosmicAppLibrary`. Use the stock button's mechanism. | `busctl` introspect. |
| Can an applet read the window list? | Yes, through the cosmic toplevel-info/management protocols on the host display, as `cosmic-app-list` does (`X-HostWaylandDisplay=true`). | `/usr/share/applications/com.system76.CosmicAppList.desktop`. |
| Where is the applet in the panel? | Each instance gets `COSMIC_PANEL_NAME`, `COSMIC_PANEL_ANCHOR`, `COSMIC_PANEL_OUTPUT`. Layout is in `~/.config/cosmic/com.system76.CosmicPanel.<name>/v1/` (`anchor`, `expand_to_edges`, `plugins_wings`, `output`). | Your panel: `anchor Top`, `expand_to_edges true`, `output All`, stock Workspaces Button first in the left wing. |
| Hover/click input | `widget::mouse_area` has `on_press`, `on_right_press`, `on_middle_press`, `on_scroll`, `on_enter`/`on_exit`. `core.applet.applet_tooltip` gives a panel tooltip. | libcosmic `dd108aa` in `.cache/cargo`; `applets/system/src/app.rs:518` already uses `mouse_area`. |

No upstream hot-corner feature exists or is in progress: the `hot-corner` strings in
cosmic-settings are unused; there is no code in cosmic-comp or cosmic-settings master; cosmic-epoch#667
has been open since 2024-08 with no System76 response (checked 2026-11-28).

## Sources to port

Port, don't rewrite: keep upstream code near-verbatim under `src/upstream/<source>/`, note the
base commit, mark every change, and put our adapters in `src/adapter/`. If a port is blocked
(e.g. by a libcosmic mismatch), stop and report instead of rewriting. Record all of this in
`applets/overview/UPSTREAM.md`, as the system applet does.

| What | From | Base | License |
|---|---|---|---|
| Panel button (icon/text presentation, launching the target) | System76 `cosmic-applets/cosmic-panel-button` | `cb3ea91` (installed) | GPL-3.0-only (check the repo `LICENSE`; the Debian copyright file says MPL-2.0) |
| Toplevel list + activate | System76 `cosmic-applets/cosmic-app-list` (toplevel subscription and activation only, not its dock UI) | `cb3ea91` | same |
| Hot corner surface | `github.com/lethevimlet/cosmic-applets`, `cosmic-applet-hot-corner/src/corner.rs` | `83ec86c` (2026-08-30) | GPL-3.0-only |
| Overview D-Bus proxy | same repo, `main.rs` (`Show` only); we add `Hide` and the signals | `83ec86c` | GPL-3.0-only |

Keep each file's copyright line and SPDX header. None of it goes into `common/` (see
`docs/LICENSING.md`).

## Triggers and actions

Config (cosmic-config, `at.hoeggi.CosmicAppletOverview/v1`):

```rust
enum Action { None, Overview, AppLibrary, WindowList, Settings }

struct Config {
    presentation: Presentation,   // Icon | Text
    left_click: Action,           // default Overview
    right_click: Action,          // default WindowList
    middle_click: Action,         // default None
    hot_corner: HotCorner,
}

struct HotCorner {
    enabled: bool,                // default false
    action: Action,               // Overview | AppLibrary | None only
    only_when_in_corner: bool,    // default true
}
```

Rules:
- **Overview** and **App Library** toggle (Show/Hide; Activate).
- **WindowList** and **Settings** open the applet popup on that page. Clicking the same trigger again
  closes it.
- **The hot corner can't open popups.** An applet popup is normally tied to a click on the applet,
  and the hot corner has none, so the compositor may refuse or misplace the popup. The settings page
  offers only Overview, App Library and None for it. A later spike may revisit this.
- **Settings must stay reachable.** The window list always ends with a "Settings…" entry. If no
  click maps to Settings or WindowList, the settings page refuses to save that combination.
- Defaults behave like the stock button (left click opens the overview), so the applet can be
  swapped in without surprises.

## Hot corner

Based on `corner.rs`, with these changes:

| Gap in the source | Change |
|---|---|
| Every instance creates corners on **every** output. With `output: All` (one instance per monitor), that stacks corners and fires repeatedly. | Bind only the output whose `wl_output` name (v4 `name` event) equals `COSMIC_PANEL_OUTPUT`. |
| Always top-left, regardless of where the applet is | The corner follows the panel: top-left for `Top`/`Left` panels. Other anchors: see open questions. |
| No "is the applet in the corner" check | If `only_when_in_corner`: the panel anchor is `Top` or `Left`, `expand_to_edges` is true, and our APP_ID is the **first entry of the first list in `plugins_wings`**. Re-check on config changes (watch the panel config), and create or destroy the surface to match. |
| Fires over fullscreen apps (overlay layer) | Pause **per output** while **any** fullscreen toplevel is visible on it: fullscreen state, on this output (toplevel output enter/leave), on that output's active workspace, not minimized. Focus doesn't matter: a fullscreen video on the middle monitor pauses the middle corner even while you work on another monitor, and the other monitors' corners stay live. Each instance owns one output, so it only looks at its own output. Uses the toplevel state from the window-list code. |
| Starts and stops only with the applet | The surface follows `hot_corner.enabled` live. |

Keep from the source: the 4 px transparent shm surface, `exclusive_zone(-1)`, no keyboard input,
a **1 s startup grace** (login puts the pointer in the corner), and a **400 ms cooldown**.

## Window list (popup)

- One row per toplevel: app icon, title, app name, active window highlighted. Click to activate
  (and unminimize). Middle-click to close is optional, a stretch goal.
- Sort the current workspace first, then the others, grouped by workspace, using toplevel
  workspace info. Keep it simple if the protocol makes this awkward.
- Footer: "Settings…".
- Live updates while open, through the toplevel subscription.

## Settings page

- Presentation: Icon / Text.
- Left / Right / Middle click: action picker each.
- Hot corner: on/off, action, "Only when this applet is in the screen corner". Show a status line
  when it's inactive and why (e.g. "Not first in the panel's left section").
- Follow the system applet's settings page pattern (`applets/system`).

Strings via `fl!()` in `i18n/en/`, SPDX headers, `tracing` logs.

## Milestones

| # | Milestone | Est. |
|---|---|---|
| 0 | Scaffold: crate (GPL), packaging, desktop file with `X-HostWaylandDisplay=true`, config, `UPSTREAM.md` | ½ d |
| 1 | Panel button port: icon/text presentation, tooltip, overview toggle over D-Bus (Show/Hide + signals), App Library | ½ d |
| 2 | Trigger → action mapping, popup pages, settings page | ½ d |
| 3 | Window list: port the toplevel subscription and activation, popup UI | 1–1½ d |
| 4 | Hot corner: port `corner.rs`, per-output binding, corner check, fullscreen pause, live on/off | 1 d |
| | **Total** | **~3½–4 d** |

Each milestone: quick per-applet check (fmt, clippy `-p cosmic-applet-overview`, its tests)
before committing. Full `make check test` only on merge to `main`. All builds go through `make`
in the Podman container.

Testing:
- Unit tests for the corner check (panel config → in-corner yes/no), trigger mapping, the
  settings-reachable rule, and window sorting.
- Manual: replace the stock Workspaces Button in your panel. Check that login doesn't open the overview,
  each monitor's corner works once, a fullscreen video on one monitor pauses only that
  monitor's corner (also while another monitor has focus, and again after switching that
  monitor's workspace away from the video), and the corner turns off when the
  applet moves out of first position.

## Open questions

1. **Name**: `overview`, or something else?
2. **Other panel anchors**: for a `Bottom` or `Right` panel, should the corner be bottom-left /
   top-right (the applet's own corner), or always top-left like GNOME? Proposal: the applet's
   corner, so "only when in corner" means exactly what it says.
3. **Initial overview state**: there's no "is shown" property, only signals. Assume hidden at
   startup; if `Hide` is a no-op when hidden and `Show` when shown, the first toggle is
   self-correcting. Verify in milestone 1.
4. **Toplevel protocol versions** on 1.11 (cosmic vs `ext-foreign-toplevel`): follow whatever
   `cosmic-app-list` at `cb3ea91` uses.
5. **Toplevel → output on 1.11**: the fullscreen pause needs each toplevel's output and
   workspace. `cosmic-app-list` groups windows by output, so the data should be there; confirm
   in milestone 3. A window spanning two outputs counts for both.
6. **libcosmic version**: the workspace pins `dd108aa`. If `cb3ea91`'s app-list code needs a
   newer one, stop and decide (see the system applet's round 2 for how that went).

Not in v1: popups from the hot corner, scroll triggers, multiple corners, a pressure threshold, and
window thumbnails. (A hold delay was added after v1 testing.)
