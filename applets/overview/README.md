# COSMIC Overview applet

A replacement for COSMIC's Workspaces button, with a hot corner and a window list. The plan is
in [docs/PLAN-overview-applet.md](../../docs/PLAN-overview-applet.md).

- **Panel button:** its own symbolic icon, recoloured to the theme, or the text "Workspaces"
  (Automatic, Icon or Text in the settings).
- **Clicks:** left, right and middle click each open the workspaces overview, the App Library,
  the window list or the applet settings, or do nothing. One click always has to reach the
  window list or the settings.
- **Hot corner:** opens the overview (or the App Library) when the pointer hits the screen
  corner next to the panel's start. Optionally only while this applet is the first one in the
  panel. An optional delay (up to 1 s) makes the pointer stay in the corner before it
  triggers. Paused on a display while a fullscreen window is shown there; other displays keep
  theirs.
- **Window list:** windows on the shown workspaces first, then the others. Click to switch,
  middle-click to close.

Defaults behave like the stock button: left click opens the overview, right click the window
list, the hot corner is off.

## License

GPL-3.0-only, unlike most of this repository: it ports code from System76's
[cosmic-applets](https://github.com/pop-os/cosmic-applets) and from
[lethevimlet/cosmic-applets](https://github.com/lethevimlet/cosmic-applets). See
[UPSTREAM.md](UPSTREAM.md), [LICENSE](LICENSE) and
[docs/LICENSING.md](../../docs/LICENSING.md).
