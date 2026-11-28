// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

//! From System76's `cosmic-applets/cosmic-panel-button/src/lib.rs` and `src/config.rs` at
//! `cb3ea91`: the panel button (icon or text presentation, tooltip) and the target's desktop
//! entry lookup. Changes are marked `overview-applet:`.

use cosmic::desktop::fde::{self, DesktopEntry, get_languages_from_env};
use cosmic::widget::space;
use cosmic::{
    applet::{
        Size,
        cosmic_panel_config::{PanelAnchor, PanelSize},
    },
    iced::widget::row,
    iced::{self, Length},
    surface,
    widget::{Id, autosize},
};
use serde::{Deserialize, Serialize};
use std::{fs, sync::LazyLock};

pub static AUTOSIZE_MAIN_ID: LazyLock<Id> = LazyLock::new(|| Id::new("autosize-main"));

#[derive(Debug, Clone, Default)]
pub struct Desktop {
    pub name: String,
    pub icon: Option<String>,
    // overview-applet: `exec` dropped; the overview is opened over D-Bus (see `overview.rs`).
}

// From `config.rs`.
#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub enum Override {
    Icon,
    Text,
}

// overview-applet: a method of upstream's `Button`; takes the core instead of `&self`.
pub fn icon_button_from_handle<'a, Message: Clone + 'static>(
    core: &cosmic::app::Core,
    icon: cosmic::widget::icon::Handle,
) -> cosmic::widget::Button<'a, Message> {
    let theme = cosmic::theme::active();
    let _theme = theme.cosmic();

    let suggested = core.applet.suggested_size(icon.symbolic);
    let (major_padding, applet_padding_minor_axis) = core.applet.suggested_padding(icon.symbolic);
    let (horizontal_padding, vertical_padding) = if core.applet.is_horizontal() {
        (major_padding, applet_padding_minor_axis)
    } else {
        (applet_padding_minor_axis, major_padding)
    };
    let symbolic = icon.symbolic;

    cosmic::widget::button::custom(
        cosmic::widget::layer_container(
            cosmic::widget::icon(icon)
                .class(if symbolic {
                    cosmic::theme::Svg::Custom(std::rc::Rc::new(|theme| {
                        cosmic::iced::widget::svg::Style {
                            color: Some(theme.cosmic().background(theme.transparent).on.into()),
                        }
                    }))
                } else {
                    cosmic::theme::Svg::default()
                })
                .width(Length::Fixed(suggested.0 as f32))
                .height(Length::Fixed(suggested.1 as f32)),
        )
        .center(Length::Fill),
    )
    .width(Length::Fixed((suggested.0 + 2 * horizontal_padding) as f32))
    .height(Length::Fixed((suggested.1 + 2 * vertical_padding) as f32))
    .class(cosmic::theme::Button::AppletIcon)
}

/// Upstream's `view`.
///
/// overview-applet: a free function. `force_presentation` comes from our config instead of
/// upstream's per-panel config; `on_press` is our left-click action instead of `Msg::Press`;
/// `wrap` puts our `mouse_area` (right and middle click) around the button.
pub fn view<'a, Msg: Clone + 'static>(
    core: &'a cosmic::app::Core,
    desktop: &'a Desktop,
    force_presentation: Option<Override>,
    on_press: Msg,
    on_surface: impl Fn(surface::Action<Msg>) -> Msg + 'static,
    wrap: impl FnOnce(cosmic::Element<'a, Msg>) -> cosmic::Element<'a, Msg>,
) -> cosmic::Element<'a, Msg> {
    // currently, panel being anchored to the left or right is a hard
    // override for icon, later if text is updated to wrap, we may
    // use Override::Text to override this behavior
    autosize::autosize(
        if desktop.icon.is_some()
            && matches!(core.applet.anchor, PanelAnchor::Left | PanelAnchor::Right)
            || matches!(force_presentation, Some(Override::Icon))
            || matches!(
                (&core.applet.size, &force_presentation),
                (
                    Size::PanelSize(PanelSize::S | PanelSize::M | PanelSize::L | PanelSize::XL),
                    None
                )
            )
        {
            cosmic::Element::from(
                core.applet.applet_tooltip::<Msg>(
                    wrap(
                        icon_button_from_handle(
                            core,
                            // overview-applet: a fallback icon instead of `unwrap()`.
                            cosmic::widget::icon::from_name(
                                desktop
                                    .icon
                                    .clone()
                                    .unwrap_or_else(|| FALLBACK_ICON.to_owned()),
                            )
                            .handle(),
                        )
                        .on_press_down(on_press)
                        .into(),
                    ),
                    desktop.name.clone(),
                    false,
                    on_surface,
                    None,
                ),
            )
        } else {
            let content = row!(
                core.applet.text(&desktop.name),
                space::vertical().height(Length::Fixed(
                    (core.applet.suggested_size(true).1 + 2 * core.applet.suggested_padding(true).1)
                        as f32
                ))
            )
            .align_y(iced::Alignment::Center);
            wrap(
                cosmic::widget::button::custom(content)
                    .padding([0, core.applet.suggested_padding(true).0])
                    .class(cosmic::theme::Button::AppletIcon)
                    .on_press_down(on_press)
                    .into(),
            )
        },
        AUTOSIZE_MAIN_ID.clone(),
    )
    .into()
}

// overview-applet: used when the target's desktop entry has no icon.
const FALLBACK_ICON: &str = "preferences-workspaces-symbolic";

/// The desktop entry lookup from upstream's `run()`.
///
/// overview-applet: returns `None` instead of panicking, so the caller can fall back.
pub fn load_desktop(id: &str) -> Option<Desktop> {
    let filename = format!("{id}.desktop");
    let locales = get_languages_from_env();

    for mut path in fde::default_paths() {
        path.push(&filename);
        if let Ok(bytes) = fs::read_to_string(&path)
            && let Ok(entry) = DesktopEntry::from_str(&path, &bytes, Some(&locales))
        {
            return Some(Desktop {
                name: entry.name(&locales)?.to_string(),
                icon: entry.icon().map(|x| x.to_string()),
            });
        }
    }
    None
}
