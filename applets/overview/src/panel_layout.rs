// SPDX-License-Identifier: GPL-3.0-only

//! Where the applet sits in its panel, from the panel's own config
//! (`com.system76.CosmicPanel.<name>/v1`), and so which screen corner is "its" corner.

use cosmic::applet::cosmic_panel_config::PanelAnchor;
use cosmic::cosmic_config::{self, CosmicConfigEntry, cosmic_config_derive::CosmicConfigEntry};

use crate::upstream::corner::Corner;

/// The panel config keys this applet reads. Other keys in that directory are ignored.
#[derive(Debug, Clone, PartialEq, CosmicConfigEntry)]
#[version = 1]
pub struct PanelLayout {
    pub anchor: PanelAnchor,
    pub expand_to_edges: bool,
    /// The applets before and after the centre: (left or top, right or bottom).
    pub plugins_wings: Option<(Vec<String>, Vec<String>)>,
}

impl Default for PanelLayout {
    fn default() -> Self {
        Self {
            anchor: PanelAnchor::Top,
            expand_to_edges: true,
            plugins_wings: None,
        }
    }
}

/// Why the hot corner is off although it's enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotInCorner {
    /// The panel doesn't reach the screen edges.
    PanelFloating,
    /// Another applet comes first in the panel's start section.
    NotFirst,
}

/// The config ID of the panel this instance runs in.
pub fn config_id(panel_name: &str) -> String {
    format!("com.system76.CosmicPanel.{panel_name}")
}

/// The screen corner next to the start of the panel: top-left for top and left panels,
/// bottom-left for bottom panels, top-right for right panels.
pub fn corner(anchor: PanelAnchor) -> Corner {
    match anchor {
        PanelAnchor::Top | PanelAnchor::Left => Corner::TopLeft,
        PanelAnchor::Bottom => Corner::BottomLeft,
        PanelAnchor::Right => Corner::TopRight,
    }
}

/// Whether `app_id` is the first applet at the start of a panel that reaches the screen edges.
pub fn check(layout: &PanelLayout, app_id: &str) -> Result<(), NotInCorner> {
    if !layout.expand_to_edges {
        return Err(NotInCorner::PanelFloating);
    }
    let first = layout
        .plugins_wings
        .as_ref()
        .and_then(|(start, _)| start.first());
    if first.map(String::as_str) != Some(app_id) {
        return Err(NotInCorner::NotFirst);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "at.hoeggi.CosmicAppletOverview";

    fn layout(expand: bool, start: &[&str]) -> PanelLayout {
        PanelLayout {
            anchor: PanelAnchor::Top,
            expand_to_edges: expand,
            plugins_wings: Some((
                start.iter().map(|s| s.to_string()).collect(),
                vec!["com.system76.CosmicAppletStatusArea".into()],
            )),
        }
    }

    #[test]
    fn first_in_an_edge_to_edge_panel() {
        assert_eq!(check(&layout(true, &[ID, "other"]), ID), Ok(()));
    }

    #[test]
    fn not_first() {
        assert_eq!(
            check(&layout(true, &["other", ID]), ID),
            Err(NotInCorner::NotFirst)
        );
    }

    #[test]
    fn only_in_the_end_section() {
        let mut l = layout(true, &["other"]);
        l.plugins_wings.as_mut().unwrap().1.insert(0, ID.into());
        assert_eq!(check(&l, ID), Err(NotInCorner::NotFirst));
    }

    #[test]
    fn floating_panel() {
        assert_eq!(
            check(&layout(false, &[ID]), ID),
            Err(NotInCorner::PanelFloating)
        );
    }

    #[test]
    fn no_wings() {
        let l = PanelLayout {
            plugins_wings: None,
            ..PanelLayout::default()
        };
        assert_eq!(check(&l, ID), Err(NotInCorner::NotFirst));
    }

    #[test]
    fn corner_follows_anchor() {
        assert_eq!(corner(PanelAnchor::Top), Corner::TopLeft);
        assert_eq!(corner(PanelAnchor::Left), Corner::TopLeft);
        assert_eq!(corner(PanelAnchor::Bottom), Corner::BottomLeft);
        assert_eq!(corner(PanelAnchor::Right), Corner::TopRight);
    }
}
