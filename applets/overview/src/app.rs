// SPDX-License-Identifier: GPL-3.0-only

use crate::adapter::windows;
use crate::config::{Action, Click, Config};
use crate::fl;
use crate::overview;
use crate::panel_layout::{self, NotInCorner, PanelLayout};
use crate::upstream::corner::{self, Corner};
use crate::upstream::panel_button::{self, Desktop};
use crate::upstream::wayland_subscription::WaylandUpdate;
use cosmic::cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cosmic::cosmic_config;
use cosmic::iced::{Subscription, window::Id};
use cosmic::prelude::*;
use cosmic::{surface, widget};
use cosmic_applet_common::{config as cfg, popup};
use std::sync::Arc;

mod settings;
mod window_list;

pub use settings::{Choice, SettingsMessage};

pub const APP_ID: &str = "at.hoeggi.CosmicAppletOverview";
/// Our panel icon, installed to hicolor by the package (`resources/icon-symbolic.svg`).
const ICON: &str = "at.hoeggi.CosmicAppletOverview-symbolic";

/// Popup height limit; the compositor slides and flips popups but doesn't shrink them.
const POPUP_MAX_HEIGHT: f32 = 700.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Windows,
    Settings,
    Choose(Choice),
}

/// Why the hot corner isn't running although it's switched on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CornerState {
    Off,
    Running,
    NotInCorner(NotInCorner),
    Failed(String),
}

/// The running hot corner monitor.
struct RunningCorner {
    params: corner::Params,
}

pub struct AppModel {
    core: cosmic::Core,
    config: Config,
    config_ctx: Option<cosmic_config::Config>,
    /// The stock Workspaces button's name and icon (its desktop entry).
    desktop: Desktop,
    popup: Option<Id>,
    page: Page,
    /// The workspaces overview is open (from its D-Bus signals).
    overview_shown: bool,
    windows: windows::Model,
    /// This panel's config ID, for watching its layout.
    panel_config_id: &'static str,
    panel_layout: PanelLayout,
    /// The output this instance's panel is on (`COSMIC_PANEL_OUTPUT`).
    output_name: Option<String>,
    corner: Option<RunningCorner>,
    corner_generation: u64,
    corner_error: Option<String>,
    /// A settings change that was refused, shown on the settings page.
    settings_notice: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Click(Click),
    PopupClosed(Id),
    Surface(surface::Action<Message>),
    Open(Page),
    UpdateConfig(Config),
    UpdatePanelLayout(PanelLayout),
    OverviewShown(bool),
    Wayland(Box<WaylandUpdate>),
    Corner(corner::Event),
    Activate(ExtForeignToplevelHandleV1),
    CloseWindow(ExtForeignToplevelHandleV1),
    Settings(SettingsMessage),
    Done,
}

impl cosmic::Application for AppModel {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &cosmic::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut cosmic::Core {
        &mut self.core
    }

    fn init(core: cosmic::Core, _flags: ()) -> (Self, Task<cosmic::Action<Message>>) {
        let (config, config_ctx) = cfg::load::<Config>(APP_ID);
        let panel_name = std::env::var("COSMIC_PANEL_NAME")
            .unwrap_or_else(|_| core.applet.panel_type.to_string());
        let panel_config_id: &'static str =
            Box::leak(panel_layout::config_id(&panel_name).into_boxed_str());
        let (panel_layout, _) = cfg::load::<PanelLayout>(panel_config_id);
        // The Workspaces entry's (translated) name for the text button; our own symbolic icon,
        // which follows the theme, instead of its full-colour app icon.
        let desktop = Desktop {
            name: panel_button::load_desktop(overview::WORKSPACES_ID)
                .map_or_else(|| fl!("workspaces"), |d| d.name),
            icon: Some(ICON.into()),
        };
        let output_name = std::env::var("COSMIC_PANEL_OUTPUT").ok();
        tracing::info!(panel = panel_name, output = ?output_name, "applet started");
        let mut app = AppModel {
            core,
            config: config.sanitized(),
            config_ctx,
            desktop,
            popup: None,
            page: Page::Windows,
            overview_shown: false,
            windows: windows::Model::default(),
            panel_config_id,
            panel_layout,
            output_name,
            corner: None,
            corner_generation: 0,
            corner_error: None,
            settings_notice: None,
        };
        app.reconcile_corner();
        (app, Task::none())
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }

    fn view(&self) -> Element<'_, Message> {
        panel_button::view(
            &self.core,
            &self.desktop,
            self.config.presentation.force(),
            Message::Click(Click::Left),
            Message::Surface,
            |button| {
                widget::mouse_area(button)
                    .on_right_press(Message::Click(Click::Right))
                    .on_middle_press(Message::Click(Click::Middle))
                    .into()
            },
        )
    }

    fn view_window(&self, _id: Id) -> Element<'_, Message> {
        let content = match self.page {
            Page::Windows => self.view_windows(),
            Page::Settings => self.view_settings(),
            Page::Choose(choice) => self.view_choice(choice),
        };
        let body = widget::container(widget::scrollable(content)).max_height(POPUP_MAX_HEIGHT);
        self.core.applet.popup_container(body).into()
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            cfg::watch::<Config>(self.core(), APP_ID).map(Message::UpdateConfig),
            cfg::watch::<PanelLayout>(self.core(), self.panel_config_id)
                .map(Message::UpdatePanelLayout),
            overview::subscription().map(Message::OverviewShown),
            windows::subscription().map(|u| Message::Wayland(Box::new(u))),
        ];
        if let Some(running) = &self.corner {
            subs.push(corner::subscription(running.params.clone()).map(Message::Corner));
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, message: Message) -> Task<cosmic::Action<Message>> {
        match message {
            Message::Click(click) => return self.perform(self.config.click(click)),
            Message::PopupClosed(id) => popup::closed(&mut self.popup, id),
            Message::Surface(action) => {
                return cosmic::task::message(cosmic::Action::Surface(action));
            }
            Message::Open(page) => {
                self.settings_notice = None;
                self.page = page;
            }
            Message::UpdateConfig(config) => {
                self.config = config.sanitized();
                self.reconcile_corner();
            }
            Message::UpdatePanelLayout(layout) => {
                self.panel_layout = layout;
                self.reconcile_corner();
            }
            Message::OverviewShown(shown) => self.overview_shown = shown,
            Message::Wayland(update) => {
                self.windows.update(*update);
                self.update_pause();
            }
            Message::Corner(corner::Event::Triggered) => {
                tracing::debug!("hot corner triggered");
                return self.perform(self.config.hot_corner.action);
            }
            Message::Corner(corner::Event::Errored(err)) => {
                tracing::error!(%err, "hot corner failed");
                self.corner_error = Some(err);
                if let Some(running) = self.corner.take() {
                    running.params.control.stop();
                }
            }
            Message::Activate(handle) => {
                self.windows.activate(handle);
                return self.close_popup();
            }
            Message::CloseWindow(handle) => self.windows.close(handle),
            Message::Settings(message) => self.update_settings(message),
            Message::Done => {}
        }
        Task::none()
    }
}

impl AppModel {
    /// Runs a click's or the hot corner's action.
    fn perform(&mut self, action: Action) -> Task<cosmic::Action<Message>> {
        match action {
            Action::None => Task::none(),
            Action::Overview => {
                let shown = self.overview_shown;
                // Optimistic; the D-Bus signals correct it.
                self.overview_shown = !shown;
                Task::perform(overview::toggle(shown), |()| {
                    cosmic::Action::App(Message::Done)
                })
            }
            Action::AppLibrary => {
                overview::spawn("cosmic-app-library");
                Task::none()
            }
            Action::WindowList => self.toggle_popup(Page::Windows),
            Action::Settings => self.toggle_popup(Page::Settings),
        }
    }

    /// Opens the popup on `page`; closes it if it's already open on that page.
    fn toggle_popup(&mut self, page: Page) -> Task<cosmic::Action<Message>> {
        if self.popup.is_some() && self.page != page {
            self.page = page;
            return Task::none();
        }
        self.page = page;
        self.settings_notice = None;
        popup::toggle_with_max_height(&self.core, &mut self.popup, POPUP_MAX_HEIGHT)
    }

    fn close_popup(&mut self) -> Task<cosmic::Action<Message>> {
        if self.popup.is_some() {
            return popup::toggle_with_max_height(&self.core, &mut self.popup, POPUP_MAX_HEIGHT);
        }
        Task::none()
    }

    /// What the hot corner should be doing now.
    pub fn corner_state(&self) -> CornerState {
        let hot_corner = &self.config.hot_corner;
        if !hot_corner.enabled || hot_corner.action == Action::None {
            return CornerState::Off;
        }
        if hot_corner.only_when_in_corner
            && let Err(why) = panel_layout::check(&self.panel_layout, APP_ID)
        {
            return CornerState::NotInCorner(why);
        }
        if let Some(err) = &self.corner_error {
            return CornerState::Failed(err.clone());
        }
        CornerState::Running
    }

    fn wanted_corner(&self) -> Option<Corner> {
        (self.corner_state() == CornerState::Running)
            .then(|| panel_layout::corner(self.panel_layout.anchor))
    }

    /// Starts, moves or stops the hot corner to match the config and the panel layout.
    fn reconcile_corner(&mut self) {
        let wanted = self.wanted_corner();
        let current = self.corner.as_ref().map(|r| r.params.corner);
        if wanted == current {
            self.apply_delay();
            return;
        }
        if let Some(running) = self.corner.take() {
            running.params.control.stop();
        }
        if let Some(corner) = wanted {
            self.corner_generation += 1;
            let params = corner::Params {
                generation: self.corner_generation,
                corner,
                output: self.output_name.clone(),
                control: Arc::new(corner::Control::default()),
            };
            tracing::info!(?corner, output = ?self.output_name, "hot corner on");
            self.corner = Some(RunningCorner { params });
            self.apply_delay();
            self.update_pause();
        } else {
            tracing::info!("hot corner off");
        }
    }

    /// Passes the configured hold time to the running corner; it applies from the next enter.
    fn apply_delay(&self) {
        if let Some(running) = &self.corner {
            running.params.control.delay_ms.store(
                self.config.hot_corner.delay_ms,
                std::sync::atomic::Ordering::Relaxed,
            );
        }
    }

    /// Pauses this output's corner while a fullscreen window is visible on it.
    fn update_pause(&self) {
        let (Some(running), Some(output)) = (&self.corner, &self.output_name) else {
            return;
        };
        let paused = self.windows.fullscreen_on(output);
        let control = &running.params.control;
        if control
            .paused
            .swap(paused, std::sync::atomic::Ordering::Relaxed)
            != paused
        {
            tracing::info!(paused, "hot corner pause changed");
        }
    }
}
