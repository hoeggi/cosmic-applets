// SPDX-License-Identifier: GPL-3.0-only

mod adapter;
mod app;
mod config;
mod i18n;
mod overview;
mod panel_layout;
mod ui;
mod upstream;

fn main() -> cosmic::iced::Result {
    cosmic_applet_common::init_logging("cosmic_applet_overview");

    let requested_languages = i18n_embed::DesktopLanguageRequester::requested_languages();
    i18n::init(&requested_languages);

    cosmic::applet::run::<app::AppModel>(())
}
