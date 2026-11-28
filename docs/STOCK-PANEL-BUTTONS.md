# Stock COSMIC panel buttons: icons instead of text

COSMIC ships two launcher buttons you can add to the panel or dock: **Workspaces Button** and
**App Library Button**. They come from System76's `cosmic-applets` package, not from this repo.
Out of the box they show the text "Workspaces" / "Applications" in the top panel, and when
switched to icons they use the full-colour app icons, which ignore the theme.

Both can be fixed with user config alone. Nothing here needs a rebuild, and nothing in this
repo depends on it. It's a per-user desktop tweak, recorded here so it can be redone on a new
machine.

Tested with `cosmic-applets` 1.11.0 on Pop!_OS 24.04.

## How the buttons work

Both are the same binary, `cosmic-panel-button`, started with the desktop file id of the app
to toggle (see `/usr/share/applications/com.system76.CosmicPanel*Button.desktop`):

| Panel entry        | Command                                               |
|--------------------|-------------------------------------------------------|
| Workspaces Button  | `cosmic-panel-button com.system76.CosmicWorkspaces`   |
| App Library Button | `cosmic-panel-button com.system76.CosmicAppLibrary`   |
| Launcher Button    | `cosmic-panel-button com.system76.CosmicLauncher`     |

The button has no icon of its own. It shows the `Icon=` of the target app's desktop file.

## 1. Show icons instead of text

`~/.config/cosmic/com.system76.CosmicPanelButton/v1/configs`:

```ron
{
    "Panel": (
        force_presentation: Some(Icon),
    ),
    "Dock": (
        force_presentation: Some(Icon),
    ),
}
```

- The keys are panel names, the same as in `com.system76.CosmicPanel.Panel` / `.Dock`.
- Values: `Some(Icon)`, `Some(Text)`, or `None` for the default. The default is text in the
  panel and icons in the dock.
- The applet watches this config, so the change applies without a restart.

## 2. Theme-coloured (symbolic) icons

To get monochrome icons that follow the theme colour, override the two target desktop files
with local copies that point `Icon=` at symbolic icons:

```sh
mkdir -p ~/.local/share/applications
cd ~/.local/share/applications
sed 's/^Icon=.*/Icon=preferences-workspaces-symbolic/' \
    /usr/share/applications/com.system76.CosmicWorkspaces.desktop \
    > com.system76.CosmicWorkspaces.desktop
sed 's/^Icon=.*/Icon=view-app-grid-symbolic/' \
    /usr/share/applications/com.system76.CosmicAppLibrary.desktop \
    > com.system76.CosmicAppLibrary.desktop
killall cosmic-panel   # it respawns; the button reads the desktop file at startup
```

| Button       | Icon                               | From                                   |
|--------------|------------------------------------|----------------------------------------|
| Workspaces   | `preferences-workspaces-symbolic`  | Cosmic theme (also used in Settings)   |
| Applications | `view-app-grid-symbolic`           | Pop theme (Cosmic inherits `Pop,hicolor`) |

Side effects:
- Workspaces and App Library also show the monochrome icon anywhere else they appear, like
  launcher search results.
- The local copies shadow the packaged files, so later package updates to those two desktop
  files are not picked up. Re-run the commands after a COSMIC upgrade if anything looks off.

## Undo

```sh
rm ~/.config/cosmic/com.system76.CosmicPanelButton/v1/configs
rm ~/.local/share/applications/com.system76.CosmicWorkspaces.desktop \
   ~/.local/share/applications/com.system76.CosmicAppLibrary.desktop
killall cosmic-panel
```

## Source and license

The button's source is in `cosmic-panel-button/` in https://github.com/pop-os/cosmic-applets.
It is System76 code. If any of it is ever adapted into this repo, the GPL rules in
[LICENSING.md](LICENSING.md) apply.
