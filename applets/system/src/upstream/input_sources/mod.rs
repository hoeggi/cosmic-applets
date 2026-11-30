// Copyright 2024 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

//! Ported from pop-os/cosmic-applets cosmic-applet-input-sources/src/lib.rs at ecb6b61
//! (unchanged up to cb3ea91): the privileged Wayland socket from `run`, `ActiveLayout`,
//! `update_xkb`, the `SetActiveLayout` handler and the subscriptions, as free functions. Bodies
//! are upstream's; changes are marked `system-applet:`. The applet struct, its popup and
//! `localize.rs` are left out. `crate::adapter::input_sources` uses it.

// system-applet: our workspace denies these warnings (clippy -D warnings); upstream's code is
// kept as is and the lints are allowed for this module instead.
#![allow(clippy::collapsible_if, clippy::let_and_return, clippy::manual_map)]

pub mod wayland;

use cctk::{
    cosmic_protocols::keyboard_layout::v1::client::zcosmic_keyboard_layout_v1::ZcosmicKeyboardLayoutV1,
    wayland_client::{Connection, Proxy, backend::Backend},
};
use cosmic::{
    app::Core,
    iced::{
        self, Subscription,
        event::wayland::{Event as WaylandEvent, OutputEvent},
    },
};
use cosmic_comp_config::{CosmicCompConfig, XkbConfig};
use std::os::unix::{
    io::{FromRawFd, RawFd},
    net::UnixStream,
};
use xkb_data::KeyboardLayout;

// system-applet: the input-sources parts of upstream's `Message`.
#[derive(Clone, Debug)]
pub enum Event {
    CompConfig(Box<CosmicCompConfig>),
    WaylandConnection(Backend),
    Wayland(wayland::Event),
}

// system-applet: the socket part of upstream's `run`.
pub fn privileged_connection() -> Option<Connection> {
    let socket = std::env::var("X_PRIVILEGED_WAYLAND_SOCKET")
        .ok()
        .and_then(|fd| {
            fd.parse::<RawFd>()
                .ok()
                .map(|fd| unsafe { UnixStream::from_raw_fd(fd) })
        });
    let wayland_connection = if let Some(socket) = socket {
        Some(Connection::from_socket(socket).unwrap())
    } else {
        None
    };
    wayland_connection
}

// system-applet: the layout data part of upstream's `run`; an error leaves the list empty
// instead of ending the applet.
pub fn all_layouts() -> Vec<KeyboardLayout> {
    match xkb_data::all_keyboard_layouts() {
        Ok(layouts) => layouts.layout_list.layout,
        Err(why) => {
            tracing::error!("could not get keyboard layouts data: {:?}", why);
            Vec::new()
        }
    }
}

// system-applet: fields `pub` for the adapter.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ActiveLayout {
    pub layout: String,
    pub description: String,
    pub variant: String,
}

// system-applet: upstream's `Message::SetActiveLayout` handler.
pub fn set_active_layout(keyboard_layout: Option<&ZcosmicKeyboardLayoutV1>, pos: usize) {
    if let Some(keyboard_layout) = keyboard_layout {
        keyboard_layout.set_group(pos as u32);
        if let Some(backend) = keyboard_layout.backend().upgrade() {
            let _ = backend.flush();
        }
    }
}

// system-applet: upstream's `subscription` without the rectangle tracker, mapped to `Event`.
pub fn subscription(core: &Core, wayland_connection: Option<&Connection>) -> Subscription<Event> {
    let mut subscriptions = vec![core.watch_config("com.system76.CosmicComp").map(|update| {
        if !update.errors.is_empty() {
            tracing::error!(
                "errors loading config {:?}: {:?}",
                update.keys,
                update.errors
            );
        }
        Event::CompConfig(Box::new(update.config))
    })];
    subscriptions.push(if let Some(connection) = wayland_connection {
        wayland::subscription(connection.clone()).map(Event::Wayland)
    } else {
        iced::event::listen_with(|evt, _, _| match evt {
            iced::Event::PlatformSpecific(iced::event::PlatformSpecific::Wayland(evt)) => {
                if let WaylandEvent::Output(OutputEvent::Created(_), output) = evt {
                    if let Some(backend) = output.backend().upgrade() {
                        return Some(Event::WaylandConnection(backend));
                    }
                }
                None
            }
            _ => None,
        })
    });
    Subscription::batch(subscriptions)
}

// system-applet: upstream's `Window::update_xkb`, taking the layout data instead of `self`.
pub fn update_xkb(all_layouts: &[KeyboardLayout], xkb: &XkbConfig) -> Vec<ActiveLayout> {
    let mut active_layouts = Vec::new();

    let layouts = xkb.layout.split_terminator(',');

    let variants = xkb
        .variant
        .split_terminator(',')
        .chain(std::iter::repeat(""));

    'outer: for (layout, variant) in layouts.zip(variants) {
        // system-applet: upstream's `println!("{layout} : {variant}")` as a debug log.
        tracing::debug!("{layout} : {variant}");
        for xkb_layout in all_layouts {
            if layout != xkb_layout.name() {
                continue;
            }

            if variant.is_empty() {
                let active_layout = ActiveLayout {
                    description: xkb_layout.description().to_owned(),
                    layout: layout.to_owned(),
                    variant: variant.to_owned(),
                };

                active_layouts.push(active_layout);
                continue 'outer;
            }

            let Some(xkb_variants) = xkb_layout.variants() else {
                continue;
            };

            for xkb_variant in xkb_variants {
                if variant != xkb_variant.name() {
                    continue;
                }

                let active_layout = ActiveLayout {
                    description: xkb_variant.description().to_owned(),
                    layout: layout.to_owned(),
                    variant: variant.to_owned(),
                };

                active_layouts.push(active_layout);
                continue 'outer;
            }
        }
    }

    active_layouts
}
