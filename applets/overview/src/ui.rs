// SPDX-License-Identifier: GPL-3.0-only

//! View building blocks, as in the system applet.

use cosmic::applet::padded_control;
use cosmic::iced::{Alignment, Length};
use cosmic::prelude::*;
use cosmic::widget::{self, icon, text};
use cosmic_applet_common::widgets::icon_button;

/// Page header: optional back arrow and a title.
pub fn page_header<'a, M: Clone + 'static>(title: String, back: Option<M>) -> Element<'a, M> {
    let mut row = widget::Row::new().spacing(8).align_y(Alignment::Center);
    if let Some(back) = back {
        row = row.push(icon_button("go-previous-symbolic").on_press(back));
    }
    row = row.push(text::heading(title).width(Length::Fill));
    padded_control(row).padding([4, 12]).into()
}

/// Small muted group label.
pub fn group_label<M: 'static>(label: String) -> Element<'static, M> {
    padded_control(text::caption_heading(label))
        .padding([6, 16, 0, 16])
        .into()
}

/// One line, cut with "…" at the end.
pub fn one_line<'a>(
    t: cosmic::widget::Text<'a, cosmic::Theme>,
) -> cosmic::widget::Text<'a, cosmic::Theme> {
    use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit, Wrapping};
    t.wrapping(Wrapping::None)
        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
}

/// A setting that opens a choice page: label, current value, chevron.
pub fn value_row<'a, M: Clone + 'static>(
    label: String,
    value: String,
    on_press: M,
) -> Element<'a, M> {
    cosmic::applet::menu_button(
        widget::Row::new()
            .push(text::body(label).width(Length::Fill))
            .push(text::body(value))
            .push(
                icon::from_name("go-next-symbolic")
                    .size(16)
                    .symbolic(true)
                    .icon(),
            )
            .spacing(8)
            .align_y(Alignment::Center),
    )
    .on_press(on_press)
    .into()
}

/// A selectable row with a check mark when selected.
pub fn choice_row<'a, M: Clone + 'static>(
    name: String,
    selected: bool,
    on_press: M,
) -> Element<'a, M> {
    let check: Element<'a, M> = if selected {
        icon::from_name("object-select-symbolic")
            .size(16)
            .symbolic(true)
            .icon()
            .into()
    } else {
        widget::Space::new()
            .width(Length::Fixed(16.0))
            .height(Length::Fixed(16.0))
            .into()
    };
    cosmic::applet::menu_button(
        widget::Row::new()
            .push(text::body(name).width(Length::Fill))
            .push(check)
            .spacing(12)
            .align_y(Alignment::Center),
    )
    .on_press(on_press)
    .into()
}

/// Label, optional note, toggler.
pub fn toggle_row<'a, M: 'static>(
    label: String,
    note: Option<String>,
    on: bool,
    message: impl Fn(bool) -> M + 'a,
) -> Element<'a, M> {
    let mut info = widget::Column::new().push(text::body(label));
    if let Some(note) = note {
        info = info.push(text::caption(note));
    }
    padded_control(
        widget::Row::new()
            .push(info.width(Length::Fill))
            .push(widget::toggler(on).on_toggle(message))
            .spacing(12)
            .align_y(Alignment::Center),
    )
    .padding([4, 16])
    .into()
}

/// Muted explanation.
pub fn note<M: 'static>(message: String) -> Element<'static, M> {
    padded_control(text::caption(message))
        .padding([4, 16])
        .into()
}
