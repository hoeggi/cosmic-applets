# Changelog

All notable changes to `cosmic-applet-overview` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/). Releases are tagged `overview-v<version>`.

## [0.1.1] - 2026-11-30

### Changed
- The panel button uses its own symbolic icon, which follows the panel's text colour, instead of
  the Workspaces app's full-colour icon.

## [0.1.0] - 2026-11-28

### Added
- First release: a replacement for COSMIC's Workspaces button, shown as the stock button's icon
  or text (Automatic, Icon or Text).
- Left, right and middle click can each open the workspaces overview, the App Library, the window
  list or the applet settings, or do nothing. One click always keeps the window list or the
  settings reachable. By default left click opens the overview and right click the window list.
- Hot corner: opens the workspaces overview or the App Library when the pointer reaches the
  screen corner at the start of the panel. Each display has its own corner. It can be limited to
  when this applet is the first one in the panel, and given a delay (up to 1 s) the pointer has
  to stay in the corner. It pauses on a display while a fullscreen window is shown there.
- Window list: windows on the workspaces shown right now first, then the others. Click a window
  to switch to it, middle-click to close it.
