// SPDX-License-Identifier: GPL-3.0-only

//! The Keyboard tile and the Input sources page.

use super::{AppModel, Message, Page};
use crate::fl;
use crate::ui;
use cosmic::prelude::*;
use cosmic::widget;
use cosmic_applet_common::widgets::section_divider;

const ICON: &str = "input-keyboard-symbolic";

impl AppModel {
    /// Neutral like the Network tile: the body switches to the next layout (with two or more),
    /// the chevron opens the Input sources page. Hidden until cosmic-comp's layouts are known.
    pub(super) fn input_source_tile(&self) -> Option<Element<'_, Message>> {
        let current = self.input_sources.current()?;
        let can_cycle = self.input_sources.can_switch() && self.input_sources.layouts().len() > 1;
        Some(ui::tile(
            ICON,
            fl!("keyboard"),
            current.name,
            false,
            can_cycle.then_some(Message::NextInputSource),
            Some(Message::Open(Page::InputSources)),
        ))
    }

    pub(super) fn view_input_sources(&self) -> Element<'_, Message> {
        let mut column = widget::Column::new()
            .padding([8, 0])
            .push(ui::page_header(
                fl!("input-sources"),
                None,
                Message::Open(Page::Main),
                Vec::new(),
            ))
            .push(section_divider());
        let layouts = self.input_sources.layouts();
        if layouts.is_empty() {
            column = column.push(ui::note(fl!("no-input-sources")));
        }
        let current = self.input_sources.current_index();
        let can_switch = self.input_sources.can_switch();
        for (index, layout) in layouts.into_iter().enumerate() {
            let selected = index == current;
            column = column.push(ui::choice_row(
                "",
                layout.name,
                Some(layout.code),
                selected,
                Vec::new(),
                (!selected && can_switch).then_some(Message::SelectInputSource(index)),
            ));
        }
        column
            .push(section_divider())
            .push(ui::settings_link(
                fl!("keyboard-settings"),
                Message::OpenSettings("keyboard"),
            ))
            .into()
    }
}
