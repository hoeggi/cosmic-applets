// SPDX-License-Identifier: GPL-3.0-only

//! Keyboard layouts for our UI, from upstream's input-sources applet
//! (`crate::upstream::input_sources`): the configured layouts come from cosmic-comp's config,
//! the active one and switching from the COSMIC keyboard-layout Wayland protocol, as upstream.

use crate::upstream::input_sources::{
    self as up, ActiveLayout, Event, wayland::Event as WaylandEvent,
};
use cctk::cosmic_protocols::keyboard_layout::v1::client::zcosmic_keyboard_layout_v1::ZcosmicKeyboardLayoutV1;
use cctk::wayland_client::Connection;
use cosmic::app::Core;
use cosmic::iced::Subscription;
use xkb_data::KeyboardLayout;

/// One configured layout, as a row on the Input sources page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// xkb's description, e.g. "German (no dead keys)".
    pub name: String,
    /// What upstream's panel button shows, e.g. "de (nodeadkeys)".
    pub code: String,
}

#[derive(Default)]
pub struct Model {
    /// Every layout xkb knows (upstream's `layouts`).
    all: Vec<KeyboardLayout>,
    /// The layouts set in COSMIC Settings, in their order.
    active: Vec<ActiveLayout>,
    /// Index into `active` (upstream's `current_layout`).
    current: usize,
    connection: Option<Connection>,
    keyboard_layout: Option<ZcosmicKeyboardLayoutV1>,
}

impl Model {
    /// Upstream's `run` and `init`: the panel's privileged Wayland socket, the xkb data.
    pub fn new() -> Self {
        Self {
            all: up::all_layouts(),
            connection: up::privileged_connection(),
            ..Default::default()
        }
    }

    pub fn subscription(&self, core: &Core) -> Subscription<Event> {
        up::subscription(core, self.connection.as_ref())
    }

    /// Upstream's handlers for these messages.
    pub fn event(&mut self, event: Event) {
        match event {
            Event::CompConfig(config) => {
                self.active = up::update_xkb(&self.all, &config.xkb_config);
            }
            Event::WaylandConnection(backend) => {
                if self.connection.is_none() {
                    self.connection = Some(Connection::from_backend(backend));
                }
            }
            Event::Wayland(WaylandEvent::KeyboardLayout(keyboard_layout)) => {
                self.keyboard_layout = Some(keyboard_layout);
            }
            Event::Wayland(WaylandEvent::Group(group)) => self.current = group,
        }
    }

    /// Switches to the layout at `index`; the compositor answers with the new group.
    pub fn select(&self, index: usize) {
        up::set_active_layout(self.keyboard_layout.as_ref(), index);
    }

    /// The tile's body: the next layout, after the last the first.
    pub fn select_next(&self) {
        if !self.active.is_empty() {
            self.select(next_index(self.current, self.active.len()));
        }
    }

    pub fn layouts(&self) -> Vec<Layout> {
        self.active.iter().map(layout).collect()
    }

    pub fn current_index(&self) -> usize {
        self.current
    }

    pub fn current(&self) -> Option<Layout> {
        self.active.get(self.current).map(layout)
    }

    /// Switching needs the compositor's keyboard-layout object.
    pub fn can_switch(&self) -> bool {
        self.keyboard_layout.is_some()
    }
}

fn next_index(current: usize, len: usize) -> usize {
    (current + 1) % len
}

/// Upstream's panel text: "layout (variant)", or the layout alone.
fn layout(l: &ActiveLayout) -> Layout {
    let code = if !l.variant.is_empty() {
        format!("{} ({})", l.layout, l.variant)
    } else {
        l.layout.clone()
    };
    Layout {
        name: l.description.clone(),
        code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_wraps_around() {
        assert_eq!(next_index(0, 2), 1);
        assert_eq!(next_index(1, 2), 0);
        assert_eq!(next_index(0, 1), 0);
    }

    #[test]
    fn code_like_upstreams_panel_text() {
        let plain = ActiveLayout {
            layout: "us".into(),
            description: "English (US)".into(),
            variant: String::new(),
        };
        let variant = ActiveLayout {
            layout: "de".into(),
            description: "German (no dead keys)".into(),
            variant: "nodeadkeys".into(),
        };
        assert_eq!(layout(&plain).code, "us");
        assert_eq!(layout(&variant).code, "de (nodeadkeys)");
        assert_eq!(layout(&variant).name, "German (no dead keys)");
    }
}
