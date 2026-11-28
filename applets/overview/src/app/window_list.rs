// SPDX-License-Identifier: GPL-3.0-only

//! The popup's window list.

use super::{AppModel, Message, Page};
use crate::fl;
use crate::ui;
use cosmic::iced::{Alignment, Length};
use cosmic::prelude::*;
use cosmic::widget::{self, text};
use cosmic_applet_common::widgets::section_divider;

impl AppModel {
    pub(super) fn view_windows(&self) -> Element<'_, Message> {
        let rows = self.windows.rows();
        let mut column = widget::Column::new()
            .padding([8, 0])
            .push(ui::page_header(fl!("open-windows"), None));
        if self.windows.finished {
            column = column.push(ui::note(fl!("windows-unavailable")));
        } else if rows.is_empty() {
            column = column.push(ui::note(fl!("no-windows")));
        }
        let mut shown_other_label = false;
        for (i, row) in rows.into_iter().enumerate() {
            if !row.current && !shown_other_label {
                if i > 0 {
                    column = column.push(ui::group_label(fl!("other-workspaces")));
                }
                shown_other_label = true;
            }
            let mut title = ui::one_line(text::body(row.title.clone()));
            if row.active {
                title = title.font(cosmic::font::bold());
            }
            let mut subtitle = row.app_name.clone();
            if row.minimized {
                subtitle = fl!("minimized", app = subtitle);
            }
            let content = widget::Row::new()
                .push(widget::icon(row.icon.clone()).size(24))
                .push(
                    widget::Column::new()
                        .push(title)
                        .push(ui::one_line(text::caption(subtitle)))
                        .width(Length::Fill),
                )
                .spacing(12)
                .align_y(Alignment::Center);
            let handle = row.handle.clone();
            column = column.push(
                widget::mouse_area(
                    cosmic::applet::menu_button(content).on_press(Message::Activate(row.handle)),
                )
                .on_middle_press(Message::CloseWindow(handle)),
            );
        }
        column
            .push(section_divider())
            .push(
                cosmic::applet::menu_button(text::body(fl!("applet-settings")))
                    .on_press(Message::Open(Page::Settings)),
            )
            .into()
    }
}
