// SPDX-License-Identifier: GPL-3.0-only

//! Which icons the panel button shows, and which of them are alerts.

use crate::config::PanelIcons;

/// Below this a connected Bluetooth device counts as low.
pub const BT_LOW_PERCENT: u8 = 20;

/// What the panel needs to know about each area, gathered from the backends.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// `Some(icon)` when NetworkManager is running.
    pub network: Option<&'static str>,
    pub network_connected: bool,
    pub vpn_connected: bool,
    /// A VPN went down without being switched off here.
    pub vpn_dropped: bool,
    /// `Some(powered)` with a Bluetooth adapter.
    pub bluetooth: Option<bool>,
    /// Lowest battery of a connected Bluetooth device.
    pub bluetooth_lowest: Option<u8>,
    /// `Some((icon, muted))` with an output.
    pub volume: Option<(&'static str, bool)>,
    /// `Some(icon)` with an input; the icon shows its level or that it is muted.
    pub microphone: Option<&'static str>,
    /// `Some((icon, percentage, low))` with a battery.
    pub battery: Option<(String, f64, bool)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub icon: String,
    /// Shown in the alert colour.
    pub alert: bool,
    /// Text after the icon (the battery percentage).
    pub label: Option<String>,
    /// The microphone icon: scrolling on it changes the input volume, not the output's.
    pub microphone: bool,
}

/// Panel items in a fixed order: network, VPN, Bluetooth, volume, microphone, battery. Picked
/// icons always show (red while they have a problem); unpicked ones show only as alerts, if
/// alerts are on. A muted microphone is no alert: many keep it muted on purpose.
pub fn items(state: &State, picked: &PanelIcons, show_alerts: bool, percentage: bool) -> Vec<Item> {
    let mut items = Vec::new();
    let mut add = |picked: bool, icon: String, alert: bool, label: Option<String>, microphone| {
        if picked || (show_alerts && alert) {
            items.push(Item {
                icon,
                alert,
                label,
                microphone,
            });
        }
    };
    if let Some(icon) = state.network {
        add(
            picked.network,
            icon.into(),
            !state.network_connected,
            None,
            false,
        );
    }
    if state.vpn_connected || state.vpn_dropped {
        add(
            picked.vpn && state.vpn_connected,
            "network-vpn-symbolic".into(),
            state.vpn_dropped,
            None,
            false,
        );
    }
    if let Some(powered) = state.bluetooth {
        let low = state.bluetooth_lowest.is_some_and(|p| p < BT_LOW_PERCENT);
        let icon = if powered {
            "bluetooth-active-symbolic"
        } else {
            "bluetooth-disabled-symbolic"
        };
        add(picked.bluetooth, icon.into(), low, None, false);
    }
    if let Some((icon, muted)) = state.volume {
        add(picked.volume, icon.into(), muted, None, false);
    }
    if let Some(icon) = state.microphone {
        add(picked.microphone, icon.into(), false, None, true);
    }
    if let Some((icon, percent, low)) = &state.battery {
        let label = percentage.then(|| format!("{percent:.0}%"));
        add(picked.battery, icon.clone(), *low, label, false);
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normal() -> State {
        State {
            network: Some("network-wireless-signal-excellent-symbolic"),
            network_connected: true,
            bluetooth: Some(true),
            volume: Some(("audio-volume-high-symbolic", false)),
            microphone: Some("microphone-sensitivity-high-symbolic"),
            battery: Some(("battery-level-80-symbolic".into(), 78.0, false)),
            ..State::default()
        }
    }

    fn icons(items: &[Item]) -> Vec<&str> {
        items.iter().map(|i| i.icon.as_str()).collect()
    }

    #[test]
    fn default_shows_everything_with_percentage() {
        let items = items(&normal(), &PanelIcons::default(), true, true);
        assert_eq!(items.len(), 5);
        assert_eq!(items[4].label.as_deref(), Some("78%"));
        assert!(items.iter().all(|i| !i.alert));
    }

    #[test]
    fn unpicked_icons_appear_only_as_alerts() {
        let picked = PanelIcons {
            network: true,
            vpn: false,
            bluetooth: false,
            volume: false,
            microphone: false,
            battery: true,
        };
        let shown = items(&normal(), &picked, true, true);
        assert_eq!(
            icons(&shown),
            [
                "network-wireless-signal-excellent-symbolic",
                "battery-level-80-symbolic"
            ]
        );

        let mut trouble = normal();
        trouble.network_connected = false;
        trouble.volume = Some(("audio-volume-muted-symbolic", true));
        trouble.battery = Some(("battery-level-10-symbolic".into(), 9.0, true));
        let shown = items(&trouble, &picked, true, true);
        assert_eq!(shown.len(), 3, "muted volume appears although unpicked");
        assert!(shown.iter().all(|i| i.alert));

        let quiet = items(&trouble, &picked, false, true);
        assert_eq!(quiet.len(), 2, "without alerts only picked icons show");
    }

    #[test]
    fn vpn_key_while_connected_and_red_when_dropped() {
        let mut state = normal();
        state.vpn_connected = true;
        let shown = items(&state, &PanelIcons::default(), true, false);
        assert!(icons(&shown).contains(&"network-vpn-symbolic"));

        state.vpn_connected = false;
        state.vpn_dropped = true;
        let shown = items(&state, &PanelIcons::default(), true, false);
        let vpn = shown
            .iter()
            .find(|i| i.icon == "network-vpn-symbolic")
            .unwrap();
        assert!(vpn.alert);
    }

    #[test]
    fn low_bluetooth_device_is_an_alert() {
        let mut state = normal();
        state.bluetooth_lowest = Some(15);
        let shown = items(&state, &PanelIcons::default(), true, false);
        assert!(
            shown
                .iter()
                .any(|i| i.icon == "bluetooth-active-symbolic" && i.alert)
        );
    }

    #[test]
    fn microphone_sits_between_volume_and_battery_and_scrolls_the_input() {
        let shown = items(&normal(), &PanelIcons::default(), true, false);
        assert_eq!(
            icons(&shown)[3..],
            [
                "microphone-sensitivity-high-symbolic",
                "battery-level-80-symbolic"
            ]
        );
        assert!(shown[3].microphone);
        assert!(shown.iter().filter(|i| i.microphone).count() == 1);
    }

    #[test]
    fn muted_microphone_is_no_alert() {
        let mut state = normal();
        state.microphone = Some("microphone-sensitivity-muted-symbolic");
        let picked = PanelIcons {
            microphone: false,
            ..PanelIcons::default()
        };
        let shown = items(&state, &picked, true, false);
        assert!(!shown.iter().any(|i| i.microphone), "unpicked stays hidden");

        let shown = items(&state, &PanelIcons::default(), true, false);
        let mic = shown.iter().find(|i| i.microphone).unwrap();
        assert_eq!(mic.icon, "microphone-sensitivity-muted-symbolic");
        assert!(!mic.alert);
    }
}
