// SPDX-License-Identifier: GPL-3.0-only

//! The applet's settings: button presentation, what each click does, the hot corner.

use super::{AppModel, CornerState, Message, Page};
use crate::config::{Action, Click, Config, DELAYS_MS, Presentation};
use crate::fl;
use crate::panel_layout::NotInCorner;
use crate::ui;
use cosmic::cosmic_config;
use cosmic::prelude::*;
use cosmic::widget;
use cosmic_applet_common::config as cfg;
use cosmic_applet_common::widgets::{error_text, section_divider};

/// A setting with a choice page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Presentation,
    Click(Click),
    HotCornerAction,
    HotCornerDelay,
}

#[derive(Debug, Clone)]
pub enum SettingsMessage {
    Presentation(Presentation),
    Click(Click, Action),
    HotCornerEnabled(bool),
    HotCornerAction(Action),
    HotCornerDelay(u32),
    OnlyWhenInCorner(bool),
}

fn delay_name(delay_ms: u32) -> String {
    if delay_ms == 0 {
        fl!("delay-none")
    } else {
        fl!("delay-ms", ms = delay_ms)
    }
}

fn action_name(action: Action) -> String {
    match action {
        Action::None => fl!("action-none"),
        Action::Overview => fl!("action-overview"),
        Action::AppLibrary => fl!("action-app-library"),
        Action::WindowList => fl!("action-window-list"),
        Action::Settings => fl!("action-settings"),
    }
}

fn presentation_name(presentation: Presentation) -> String {
    match presentation {
        Presentation::Auto => fl!("presentation-auto"),
        Presentation::Icon => fl!("presentation-icon"),
        Presentation::Text => fl!("presentation-text"),
    }
}

fn click_name(click: Click) -> String {
    match click {
        Click::Left => fl!("click-left"),
        Click::Right => fl!("click-right"),
        Click::Middle => fl!("click-middle"),
    }
}

impl AppModel {
    fn save(
        &mut self,
        set: impl FnOnce(&mut Config, &cosmic_config::Config) -> Result<bool, cosmic_config::Error>,
    ) {
        cfg::save(&mut self.config, self.config_ctx.as_ref(), set);
        self.reconcile_corner();
    }

    pub(super) fn update_settings(&mut self, message: SettingsMessage) {
        self.settings_notice = None;
        match message {
            SettingsMessage::Presentation(p) => {
                self.save(|c, ctx| c.set_presentation(ctx, p));
                self.page = Page::Settings;
            }
            SettingsMessage::Click(click, action) => {
                if self.config.with_click(click, action).is_none() {
                    self.settings_notice = Some(fl!("keep-settings-reachable"));
                    return;
                }
                match click {
                    Click::Left => self.save(|c, ctx| c.set_left_click(ctx, action)),
                    Click::Right => self.save(|c, ctx| c.set_right_click(ctx, action)),
                    Click::Middle => self.save(|c, ctx| c.set_middle_click(ctx, action)),
                }
                self.page = Page::Settings;
            }
            SettingsMessage::HotCornerEnabled(on) => {
                self.corner_error = None;
                let mut hot_corner = self.config.hot_corner;
                hot_corner.enabled = on;
                self.save(|c, ctx| c.set_hot_corner(ctx, hot_corner));
            }
            SettingsMessage::HotCornerAction(action) => {
                let mut hot_corner = self.config.hot_corner;
                hot_corner.action = action;
                self.save(|c, ctx| c.set_hot_corner(ctx, hot_corner));
                self.page = Page::Settings;
            }
            SettingsMessage::HotCornerDelay(delay_ms) => {
                let mut hot_corner = self.config.hot_corner;
                hot_corner.delay_ms = delay_ms;
                self.save(|c, ctx| c.set_hot_corner(ctx, hot_corner));
                self.page = Page::Settings;
            }
            SettingsMessage::OnlyWhenInCorner(on) => {
                let mut hot_corner = self.config.hot_corner;
                hot_corner.only_when_in_corner = on;
                self.save(|c, ctx| c.set_hot_corner(ctx, hot_corner));
            }
        }
    }

    pub(super) fn view_settings(&self) -> Element<'_, Message> {
        let mut column = widget::Column::new()
            .padding([8, 0])
            .push(ui::page_header(
                fl!("applet-settings-title"),
                Some(Message::Open(Page::Windows)),
            ))
            .push(section_divider())
            .push(ui::value_row(
                fl!("panel-button"),
                presentation_name(self.config.presentation),
                Message::Open(Page::Choose(Choice::Presentation)),
            ))
            .push(ui::group_label(fl!("clicks")));
        for click in [Click::Left, Click::Right, Click::Middle] {
            column = column.push(ui::value_row(
                click_name(click),
                action_name(self.config.click(click)),
                Message::Open(Page::Choose(Choice::Click(click))),
            ));
        }
        let hot_corner = self.config.hot_corner;
        column = column.push(section_divider()).push(ui::toggle_row(
            fl!("hot-corner"),
            Some(fl!("hot-corner-description")),
            hot_corner.enabled,
            |on| Message::Settings(SettingsMessage::HotCornerEnabled(on)),
        ));
        if hot_corner.enabled {
            column = column
                .push(ui::value_row(
                    fl!("hot-corner-action"),
                    action_name(hot_corner.action),
                    Message::Open(Page::Choose(Choice::HotCornerAction)),
                ))
                .push(ui::value_row(
                    fl!("hot-corner-delay"),
                    delay_name(hot_corner.delay_ms),
                    Message::Open(Page::Choose(Choice::HotCornerDelay)),
                ))
                .push(ui::toggle_row(
                    fl!("only-when-in-corner"),
                    Some(fl!("only-when-in-corner-description")),
                    hot_corner.only_when_in_corner,
                    |on| Message::Settings(SettingsMessage::OnlyWhenInCorner(on)),
                ));
            let status = match self.corner_state() {
                CornerState::Off => None,
                CornerState::Running => {
                    if self.corner.as_ref().is_some_and(|r| {
                        r.params
                            .control
                            .paused
                            .load(std::sync::atomic::Ordering::Relaxed)
                    }) {
                        Some(fl!("corner-paused"))
                    } else {
                        Some(fl!("corner-running"))
                    }
                }
                CornerState::NotInCorner(NotInCorner::NotFirst) => Some(fl!("corner-not-first")),
                CornerState::NotInCorner(NotInCorner::PanelFloating) => {
                    Some(fl!("corner-panel-floating"))
                }
                CornerState::Failed(err) => Some(fl!("corner-failed", error = err)),
            };
            if let Some(status) = status {
                column = column.push(ui::note(status));
            }
        }
        column.into()
    }

    pub(super) fn view_choice(&self, choice: Choice) -> Element<'_, Message> {
        let (title, rows): (String, Vec<Element<'_, Message>>) = match choice {
            Choice::Presentation => (
                fl!("panel-button"),
                Presentation::ALL
                    .iter()
                    .map(|&p| {
                        ui::choice_row(
                            presentation_name(p),
                            self.config.presentation == p,
                            Message::Settings(SettingsMessage::Presentation(p)),
                        )
                    })
                    .collect(),
            ),
            Choice::Click(click) => (
                click_name(click),
                Action::FOR_CLICK
                    .iter()
                    .map(|&a| {
                        ui::choice_row(
                            action_name(a),
                            self.config.click(click) == a,
                            Message::Settings(SettingsMessage::Click(click, a)),
                        )
                    })
                    .collect(),
            ),
            Choice::HotCornerAction => (
                fl!("hot-corner-action"),
                Action::FOR_HOT_CORNER
                    .iter()
                    .map(|&a| {
                        ui::choice_row(
                            action_name(a),
                            self.config.hot_corner.action == a,
                            Message::Settings(SettingsMessage::HotCornerAction(a)),
                        )
                    })
                    .collect(),
            ),
            Choice::HotCornerDelay => {
                let current = self.config.hot_corner.delay_ms;
                let mut delays = DELAYS_MS.to_vec();
                // Keep a hand-edited value selectable.
                if !delays.contains(&current) {
                    delays.push(current);
                    delays.sort_unstable();
                }
                (
                    fl!("hot-corner-delay"),
                    delays
                        .into_iter()
                        .map(|d| {
                            ui::choice_row(
                                delay_name(d),
                                current == d,
                                Message::Settings(SettingsMessage::HotCornerDelay(d)),
                            )
                        })
                        .collect(),
                )
            }
        };
        let mut column = widget::Column::new()
            .padding([8, 0])
            .push(ui::page_header(title, Some(Message::Open(Page::Settings))))
            .push(section_divider());
        for row in rows {
            column = column.push(row);
        }
        if let Some(notice) = &self.settings_notice {
            column = column
                .push(cosmic::applet::padded_control(error_text(notice.clone())).padding([4, 16]));
        }
        if choice == Choice::HotCornerAction {
            column = column.push(ui::note(fl!("hot-corner-no-popups")));
        }
        if choice == Choice::HotCornerDelay {
            column = column.push(ui::note(fl!("hot-corner-delay-description")));
        }
        column.into()
    }
}
