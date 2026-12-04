// SPDX-License-Identifier: GPL-3.0-only

//! Battery header, brightness slider and the Battery page.

use super::{AppModel, Message, Page};
use crate::adapter::battery::{self, Charge, LIMIT_PERCENT, LOW_PERCENT, PROFILES};
use crate::fl;
use crate::ui;
use crate::upstream::battery::Power;
use cosmic::applet::padded_control;
use cosmic::iced::{Alignment, Length};
use cosmic::prelude::*;
use cosmic::widget::{self, icon, text};
use cosmic_applet_common::widgets::{section_divider, status_color};
use std::time::Duration;

impl AppModel {
    /// Upstream's `SetScreenBrightness`: shown at once, then sent every 200 ms while dragging.
    pub(super) fn set_brightness(&mut self, percent: u32) -> Task<cosmic::Action<Message>> {
        if self.battery_model.drag_brightness(percent) {
            return self.brightness_debounced();
        }
        Task::none()
    }

    /// Upstream's `SetScreenBrightnessDebounced` loop; it ends when the slider is released.
    pub(super) fn brightness_debounced(&mut self) -> Task<cosmic::Action<Message>> {
        if !self.battery_model.send_brightness_while_dragging() {
            return Task::none();
        }
        Task::perform(tokio::time::sleep(Duration::from_millis(200)), |()| {
            cosmic::Action::App(Message::BrightnessDebounced)
        })
    }

    pub(super) fn brightness_slider(&self) -> Option<Element<'_, Message>> {
        let percent = self.battery_model.brightness_percent()?;
        Some(ui::slider_row(
            self.battery_model.brightness_icon(),
            None,
            percent,
            format!("{percent}%"),
            Message::Brightness,
            Some(Message::BrightnessReleased),
            Message::ScrollBrightness,
        ))
    }

    /// "78% · 3 h 40 min left" plus a meter, the power mode and a chevron to the Battery page.
    pub(super) fn battery_header(&self) -> Option<Element<'_, Message>> {
        let battery = &self.battery;
        if !battery.present {
            return None;
        }
        let low = battery.is_low();
        let mut percent = text::title4(format!("{:.0}%", battery.percentage));
        if low {
            percent = percent.class(cosmic::theme::Text::Color(status_color(false)));
        }
        let summary = widget::Row::new()
            .push(percent)
            .push(text::caption(format!("· {}", charge_text(battery))))
            .spacing(6)
            .align_y(Alignment::Center);
        let info = widget::Column::new()
            .push(summary)
            .push(meter(battery.percentage, low))
            .spacing(4)
            .width(Length::Fill);
        let mut row = widget::Row::new()
            .push(
                icon::from_name(battery.icon.clone())
                    .size(24)
                    .symbolic(true)
                    .icon(),
            )
            .push(info)
            .spacing(12)
            .align_y(Alignment::Center);
        if let Some(profile) = battery.profile {
            row = row.push(text::caption(profile_name(profile)));
        }
        row = row.push(
            icon::from_name("go-next-symbolic")
                .size(16)
                .symbolic(true)
                .icon(),
        );
        Some(
            cosmic::applet::menu_button(row)
                .on_press(Message::Open(Page::Battery))
                .into(),
        )
    }

    pub(super) fn view_battery(&self) -> Element<'_, Message> {
        let battery = &self.battery;
        let mut column = widget::Column::new()
            .padding([8, 0])
            .push(ui::page_header(
                fl!("battery"),
                None,
                Message::Open(Page::Main),
                Vec::new(),
            ))
            .push(section_divider());
        if battery.present {
            let details = charge_text(battery);
            column = column.push(
                padded_control(
                    widget::Column::new()
                        .push(
                            widget::Row::new()
                                .push(text::title3(format!("{:.0}%", battery.percentage)))
                                .push(text::caption(details))
                                .spacing(10)
                                .align_y(Alignment::Center),
                        )
                        .push(meter(battery.percentage, battery.is_low()))
                        .spacing(6),
                )
                .padding([4, 16]),
            );
        }
        // Upstream's three power profiles, once a backend (system76-power or
        // power-profiles-daemon) answered.
        if let Some(current) = battery.profile {
            column = column
                .push(section_divider())
                .push(ui::group_label(fl!("power-mode")));
            for profile in PROFILES {
                let selected = current == profile;
                column = column.push(ui::choice_row(
                    "",
                    profile_name(profile),
                    Some(profile_description(profile)),
                    selected,
                    Vec::new(),
                    (!selected).then_some(Message::SetProfile(profile)),
                ));
            }
        }
        if let Some(enabled) = battery.charge_limit {
            let end = LIMIT_PERCENT;
            column = column.push(section_divider()).push(
                padded_control(
                    widget::Row::new()
                        .push(
                            widget::Column::new()
                                .push(text::body(fl!("charge-limit", percent = end)))
                                .push(text::caption(fl!("charge-limit-description")))
                                .width(Length::Fill),
                        )
                        .push(widget::toggler(enabled).on_toggle(Message::SetChargeLimit))
                        .align_y(Alignment::Center),
                )
                .padding([4, 16]),
            );
        }
        if !battery.peripherals.is_empty() {
            column = column.push(ui::group_label(fl!("connected-devices")));
            for device in &battery.peripherals {
                column = column.push(
                    padded_control(
                        widget::Row::new()
                            .push(
                                icon::from_name(device.icon())
                                    .size(16)
                                    .symbolic(true)
                                    .icon(),
                            )
                            .push(text::body(device.name.clone()).width(Length::Fill))
                            .push(text::body(format!("{:.0}%", device.percentage)))
                            .spacing(12)
                            .align_y(Alignment::Center),
                    )
                    .padding([6, 16]),
                );
            }
        }
        column
            .push(section_divider())
            .push(ui::settings_link(
                fl!("power-settings"),
                Message::OpenSettings("power"),
            ))
            .into()
    }
}

fn meter<'a>(percentage: f64, low: bool) -> Element<'a, Message> {
    let mut bar = widget::progress_bar::determinate_linear((percentage / 100.0) as f32)
        .width(Length::Fill)
        .girth(Length::Fixed(4.0));
    if low {
        bar = bar.bar_color(status_color(false));
    }
    bar.into()
}

fn charge_text(battery: &battery::Battery) -> String {
    let time = battery.seconds_left.map(battery::duration_text);
    match (battery.charge, time) {
        (Some(Charge::Full), _) => fl!("fully-charged"),
        (Some(Charge::NotCharging), _) => fl!("not-charging"),
        (Some(Charge::Charging), Some((h, m))) => fl!("until-full", hours = h, minutes = m),
        (Some(Charge::Charging), None) => fl!("charging"),
        (_, Some((h, m))) => fl!("time-left", hours = h, minutes = m),
        _ if battery.percentage < LOW_PERCENT => fl!("battery-low"),
        _ => fl!("on-battery"),
    }
}

fn profile_name(profile: Power) -> String {
    match profile {
        Power::Battery => fl!("profile-power-saver"),
        Power::Balanced => fl!("profile-balanced"),
        Power::Performance => fl!("profile-performance"),
    }
}

fn profile_description(profile: Power) -> String {
    match profile {
        Power::Battery => fl!("profile-power-saver-description"),
        Power::Balanced => fl!("profile-balanced-description"),
        Power::Performance => fl!("profile-performance-description"),
    }
}
