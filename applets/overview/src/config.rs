// SPDX-License-Identifier: GPL-3.0-only

//! The applet's settings: how the button looks, and what each trigger does.

use cosmic::cosmic_config::{self, CosmicConfigEntry, cosmic_config_derive::CosmicConfigEntry};
use serde::{Deserialize, Serialize};

use crate::upstream::panel_button::Override;

/// What a click or the hot corner does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    None,
    /// Toggle the workspaces overview.
    Overview,
    /// Toggle the App Library.
    AppLibrary,
    /// Open the popup with the open windows.
    WindowList,
    /// Open the popup on the applet's settings.
    Settings,
}

impl Action {
    /// What a click can do.
    pub const FOR_CLICK: [Action; 5] = [
        Action::Overview,
        Action::AppLibrary,
        Action::WindowList,
        Action::Settings,
        Action::None,
    ];
    /// What the hot corner can do: no popups, since an applet popup needs a click on the
    /// applet to attach to.
    pub const FOR_HOT_CORNER: [Action; 3] = [Action::Overview, Action::AppLibrary, Action::None];

    pub fn opens_popup(self) -> bool {
        matches!(self, Action::WindowList | Action::Settings)
    }
}

/// Icon or text in the panel. `Auto` is the stock button's behaviour: text in an extra-small
/// horizontal panel, an icon otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Presentation {
    #[default]
    Auto,
    Icon,
    Text,
}

impl Presentation {
    pub const ALL: [Presentation; 3] = [Presentation::Auto, Presentation::Icon, Presentation::Text];

    /// Upstream's `force_presentation`.
    pub fn force(self) -> Option<Override> {
        match self {
            Presentation::Auto => None,
            Presentation::Icon => Some(Override::Icon),
            Presentation::Text => Some(Override::Text),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotCorner {
    pub enabled: bool,
    pub action: Action,
    /// Only when the applet is the first one in the panel's corner.
    pub only_when_in_corner: bool,
    /// How long the pointer has to stay in the corner, in milliseconds (0: at once). Missing in
    /// configs from before it existed.
    #[serde(default)]
    pub delay_ms: u32,
}

/// The hold times offered in the settings.
pub const DELAYS_MS: [u32; 5] = [0, 100, 250, 500, 1000];

impl Default for HotCorner {
    fn default() -> Self {
        Self {
            enabled: false,
            action: Action::Overview,
            only_when_in_corner: true,
            delay_ms: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, CosmicConfigEntry)]
#[version = 1]
pub struct Config {
    pub presentation: Presentation,
    pub left_click: Action,
    pub right_click: Action,
    pub middle_click: Action,
    pub hot_corner: HotCorner,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            presentation: Presentation::Auto,
            left_click: Action::Overview,
            right_click: Action::WindowList,
            middle_click: Action::None,
            hot_corner: HotCorner::default(),
        }
    }
}

/// Which click a setting is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Left,
    Right,
    Middle,
}

impl Config {
    pub fn click(&self, click: Click) -> Action {
        match click {
            Click::Left => self.left_click,
            Click::Right => self.right_click,
            Click::Middle => self.middle_click,
        }
    }

    /// The settings stay reachable when some click opens them, or opens the window list
    /// (which always ends with a link to them).
    pub fn settings_reachable(&self) -> bool {
        [self.left_click, self.right_click, self.middle_click]
            .iter()
            .any(|a| a.opens_popup())
    }

    /// `self` with `click` set to `action`, or `None` if that would make the settings
    /// unreachable.
    pub fn with_click(&self, click: Click, action: Action) -> Option<Config> {
        let mut next = self.clone();
        match click {
            Click::Left => next.left_click = action,
            Click::Right => next.right_click = action,
            Click::Middle => next.middle_click = action,
        }
        next.settings_reachable().then_some(next)
    }

    /// A hand-edited config may have locked the settings out, or given the hot corner a popup
    /// action: repair both rather than strand the user.
    pub fn sanitized(mut self) -> Config {
        if !self.settings_reachable() {
            self.right_click = Action::Settings;
        }
        if !Action::FOR_HOT_CORNER.contains(&self.hot_corner.action) {
            self.hot_corner.action = Action::Overview;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hot_corner_from_before_the_delay_keeps_its_settings() {
        let old = "(enabled: true, action: AppLibrary, only_when_in_corner: false)";
        let parsed: HotCorner = ron::from_str(old).unwrap();
        assert!(parsed.enabled);
        assert_eq!(parsed.action, Action::AppLibrary);
        assert_eq!(parsed.delay_ms, 0);
    }

    #[test]
    fn defaults_keep_settings_reachable() {
        assert!(Config::default().settings_reachable());
    }

    #[test]
    fn refuses_to_lock_settings_out() {
        let config = Config {
            left_click: Action::Overview,
            right_click: Action::WindowList,
            middle_click: Action::None,
            ..Config::default()
        };
        assert!(config.with_click(Click::Right, Action::None).is_none());
        let moved = config
            .with_click(Click::Left, Action::WindowList)
            .and_then(|c| c.with_click(Click::Right, Action::Settings))
            .unwrap();
        assert_eq!(moved.left_click, Action::WindowList);
        assert_eq!(moved.right_click, Action::Settings);
    }

    #[test]
    fn sanitize_repairs_hand_edits() {
        let config = Config {
            left_click: Action::Overview,
            right_click: Action::None,
            middle_click: Action::AppLibrary,
            hot_corner: HotCorner {
                action: Action::WindowList,
                ..HotCorner::default()
            },
            ..Config::default()
        }
        .sanitized();
        assert_eq!(config.right_click, Action::Settings);
        assert_eq!(config.hot_corner.action, Action::Overview);
    }
}
