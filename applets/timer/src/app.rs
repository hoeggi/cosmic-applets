// SPDX-License-Identifier: MPL-2.0

use crate::alert;
use crate::config::{Config, Preset, Timers};
use crate::fl;
use crate::model::{self, Panel, State, Timer};
use crate::ring;
use crate::session;
use crate::sound::{self, Alarm};
use cosmic::applet::padded_control;
use cosmic::cosmic_config::{self, CosmicConfigEntry};
use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit, Wrapping};
use cosmic::iced::widget::stack;
use cosmic::iced::widget::text::LineHeight;
use cosmic::iced::{Alignment, Color, Length, Subscription, window::Id};
use cosmic::prelude::*;
use cosmic::widget::{self, button, icon, text};
use cosmic_applet_common::leader::Leader;
use cosmic_applet_common::widgets::icon_button;
use cosmic_applet_common::{config as cfg, popup};
use std::rc::Rc;
use std::time::Duration;

pub const APP_ID: &str = "at.hoeggi.CosmicAppletTimer";

/// Below this the panel shows minutes and seconds, from here on whole minutes.
const PANEL_SECONDS_BELOW: i64 = 10 * 60 * 1000;
const PRESET_COLUMNS: usize = 3;
const LIST_MAX_HEIGHT: f32 = 360.0;
const TILE_RADIUS: f32 = 8.0;

#[derive(Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Timers,
    Settings,
}

#[derive(Default)]
pub struct AppModel {
    core: cosmic::Core,
    popup: Option<Id>,
    page: Page,
    config: Config,
    config_ctx: Option<cosmic_config::Config>,
    /// The shared timers; see [`Timers`].
    store: Timers,
    state_ctx: Option<cosmic_config::Config>,
    /// The time the view shows, updated on every tick.
    now: i64,
    /// The entry field on the timers page.
    input: String,
    /// The new-preset fields on the settings page.
    preset_name: String,
    preset_time: String,
    /// Only one of the per-output processes rings and notifies.
    leader: Leader,
    /// The ringing sound, in the leader process only.
    alarm: Option<Alarm>,
    /// The panel ring for this percentage, rebuilt only when it changes.
    ring: Option<(u8, icon::Handle)>,
}

#[derive(Debug, Clone)]
pub enum Message {
    TogglePopup,
    PopupClosed(Id),
    OpenSettings,
    CloseSettings,
    UpdateConfig(Config),
    UpdateTimers(Timers),
    Tick,
    Input(String),
    Submit,
    StartPreset(usize),
    Pause(u64),
    Resume(u64),
    Remove(u64),
    StopAll,
    Snooze(u64, u64),
    /// The finish notification of a timer was answered.
    Alert(u64, alert::Action),
    PresetName(String),
    PresetTime(String),
    AddPreset,
    RemovePreset(usize),
    MovePresetUp(usize),
    SetNotify(bool),
    SetSound(bool),
    SetRingUntilDismissed(bool),
    SetKeepTimers(bool),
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

    fn init(
        core: cosmic::Core,
        _flags: Self::Flags,
    ) -> (Self, Task<cosmic::Action<Self::Message>>) {
        let (config, config_ctx) = cfg::load::<Config>(APP_ID);
        let (store, state_ctx) = load_state();
        let mut app = AppModel {
            core,
            config,
            config_ctx,
            store,
            state_ctx,
            now: model::now_ms(),
            ..Default::default()
        };
        if session::first_in_session(APP_ID)
            && !app.config.keep_timers
            && !app.store.timers.is_empty()
        {
            tracing::info!("new session: clearing timers");
            app.change(|timers, _| timers.clear());
        }
        tracing::info!(timers = app.store.timers.len(), "applet started");
        let task = app.check_finished();
        (app, task)
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn view(&self) -> Element<'_, Self::Message> {
        let size = f32::from(self.core.applet.suggested_size(true).0);
        let content: Element<'_, Message> = match model::panel(&self.store.timers, self.now) {
            Panel::Idle => panel_svg(
                icon::from_name("alarm-symbolic").symbolic(true).handle(),
                size,
            ),
            Panel::Running {
                count,
                left_ms,
                percent,
            } => {
                let handle = match &self.ring {
                    Some((p, handle)) if *p == percent => handle.clone(),
                    _ => ring::handle(percent),
                };
                let mut ring = panel_svg(handle, size);
                if count > 1 {
                    let label = text(if count > 99 {
                        "99+".to_owned()
                    } else {
                        count.to_string()
                    })
                    .size((size * 0.5).round().max(8.0))
                    .font(cosmic::font::bold())
                    .line_height(LineHeight::Relative(1.0))
                    .class(cosmic::theme::Text::Color(on_panel(
                        &cosmic::theme::active(),
                    )));
                    ring =
                        stack![ring, widget::container(label).center(Length::Fixed(size))].into();
                }
                if self.core.applet.is_horizontal() {
                    widget::Row::new()
                        .push(ring)
                        .push(self.core.applet.text(panel_time(left_ms)))
                        .spacing(4)
                        .align_y(Alignment::Center)
                        .into()
                } else {
                    ring
                }
            }
        };

        let (major, minor) = self.core.applet.suggested_padding(true);
        let padding = if self.core.applet.is_horizontal() {
            [minor, major]
        } else {
            [major, minor]
        };
        let button = button::custom(content)
            .padding(padding)
            .class(cosmic::theme::Button::AppletIcon)
            .on_press_down(Message::TogglePopup);
        self.core
            .applet
            .autosize_window(widget::mouse_area(button).on_right_press(Message::OpenSettings))
            .into()
    }

    fn view_window(&self, _id: Id) -> Element<'_, Self::Message> {
        let content = match self.page {
            Page::Timers => self.view_timers(),
            Page::Settings => self.view_settings(),
        };
        self.core.applet.popup_container(content).into()
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        let mut subs = vec![
            cfg::watch::<Config>(self.core(), APP_ID).map(Message::UpdateConfig),
            self.core
                .watch_state::<Timers>(APP_ID)
                .map(|update| {
                    for err in update.errors.iter().filter(|e| e.is_err()) {
                        tracing::error!(%err, "timer state update error");
                    }
                    update.config
                })
                .map(Message::UpdateTimers),
        ];
        // Tick while something counts down; a finished timer only waits for the user.
        let now = model::now_ms();
        if self
            .store
            .timers
            .iter()
            .any(|t| t.state(now) == State::Running)
        {
            subs.push(cosmic::iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick));
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, message: Self::Message) -> Task<cosmic::Action<Self::Message>> {
        self.now = model::now_ms();
        let task = match message {
            Message::TogglePopup => {
                let task = popup::toggle(&self.core, &mut self.popup);
                self.page = Page::Timers;
                task
            }
            Message::PopupClosed(id) => {
                popup::closed(&mut self.popup, id);
                Task::none()
            }
            Message::OpenSettings => {
                self.page = Page::Settings;
                if self.popup.is_none() {
                    popup::toggle(&self.core, &mut self.popup)
                } else {
                    Task::none()
                }
            }
            Message::CloseSettings => {
                self.page = Page::Timers;
                Task::none()
            }
            Message::UpdateConfig(config) => {
                self.config = config;
                Task::none()
            }
            Message::UpdateTimers(store) => {
                self.store = store;
                self.check_finished()
            }
            Message::Tick => self.check_finished(),
            Message::Input(value) => {
                self.input = value;
                Task::none()
            }
            Message::Submit => {
                if let Some(entry) = model::parse(&self.input) {
                    self.input.clear();
                    self.start(entry.name, entry.secs);
                }
                Task::none()
            }
            Message::StartPreset(index) => {
                if let Some(preset) = self.config.presets.get(index).cloned() {
                    self.start(preset.name, preset.secs);
                }
                Task::none()
            }
            Message::Pause(id) => {
                self.change(|timers, now| for_id(timers, id, |t| t.pause(now)));
                Task::none()
            }
            Message::Resume(id) => {
                self.change(|timers, now| for_id(timers, id, |t| t.resume(now)));
                Task::none()
            }
            Message::Remove(id) | Message::Alert(id, alert::Action::Dismiss) => {
                self.change(|timers, _| timers.retain(|t| t.id != id));
                Task::none()
            }
            Message::StopAll => {
                self.change(|timers, now| timers.retain(|t| t.state(now) == State::Finished));
                Task::none()
            }
            Message::Snooze(id, secs) => {
                self.change(|timers, now| for_id(timers, id, |t| t.restart(secs, now)));
                Task::none()
            }
            Message::Alert(id, alert::Action::Snooze) => {
                // Only while it is still finished: it may have been snoozed or restarted
                // from the popup since.
                self.change(|timers, now| {
                    for_id(timers, id, |t| {
                        if t.state(now) == State::Finished {
                            t.restart(60, now);
                        }
                    })
                });
                Task::none()
            }
            Message::Alert(_, alert::Action::None) => Task::none(),
            Message::PresetName(value) => {
                self.preset_name = value;
                Task::none()
            }
            Message::PresetTime(value) => {
                self.preset_time = value;
                Task::none()
            }
            Message::AddPreset => {
                if let Some(entry) = model::parse(&self.preset_time) {
                    let name = match self.preset_name.trim() {
                        "" if entry.name.is_empty() => duration_label(entry.secs),
                        "" => entry.name,
                        name => name.to_owned(),
                    };
                    self.add_preset(name, entry.secs);
                    self.preset_name.clear();
                    self.preset_time.clear();
                }
                Task::none()
            }
            Message::RemovePreset(index) => {
                let mut presets = self.config.presets.clone();
                if index < presets.len() {
                    presets.remove(index);
                    self.save(|c, ctx| c.set_presets(ctx, presets));
                }
                Task::none()
            }
            Message::MovePresetUp(index) => {
                let mut presets = self.config.presets.clone();
                if index > 0 && index < presets.len() {
                    presets.swap(index - 1, index);
                    self.save(|c, ctx| c.set_presets(ctx, presets));
                }
                Task::none()
            }
            Message::SetNotify(on) => {
                self.save(|c, ctx| c.set_notify(ctx, on));
                Task::none()
            }
            Message::SetSound(on) => {
                self.save(|c, ctx| c.set_sound(ctx, on));
                if !on {
                    self.alarm = None;
                }
                Task::none()
            }
            Message::SetRingUntilDismissed(on) => {
                self.save(|c, ctx| c.set_ring_until_dismissed(ctx, on));
                Task::none()
            }
            Message::SetKeepTimers(on) => {
                self.save(|c, ctx| c.set_keep_timers(ctx, on));
                Task::none()
            }
        };
        self.after_change();
        task
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

impl AppModel {
    fn start(&mut self, name: String, secs: u64) {
        tracing::info!(name, secs, "timer started");
        self.change(|timers, now| {
            let id = model::new_id(timers);
            timers.push(Timer::new(id, name, secs, now));
        });
    }

    /// Changes the timers and stores them, so the other panel processes follow.
    fn change(&mut self, f: impl FnOnce(&mut Vec<Timer>, i64)) {
        let mut timers = self.store.timers.clone();
        f(&mut timers, self.now);
        if timers == self.store.timers {
            return;
        }
        match &self.state_ctx {
            Some(ctx) => {
                if let Err(err) = self.store.set_timers(ctx, timers.clone()) {
                    tracing::error!(%err, "failed to store timers");
                }
            }
            None => tracing::warn!("no state storage: timers are not shared or kept"),
        }
        self.store.timers = timers;
    }

    fn save(
        &mut self,
        set: impl FnOnce(&mut Config, &cosmic_config::Config) -> Result<bool, cosmic_config::Error>,
    ) {
        cfg::save(&mut self.config, self.config_ctx.as_ref(), set);
    }

    fn add_preset(&mut self, name: String, secs: u64) {
        let mut presets = self.config.presets.clone();
        presets.push(Preset { name, secs });
        self.save(|c, ctx| c.set_presets(ctx, presets));
    }

    /// Announces timers that have just finished: the first process to see them rings and
    /// notifies, and marks them as announced for the others.
    fn check_finished(&mut self) -> Task<cosmic::Action<Message>> {
        let now = self.now;
        let due: Vec<Timer> = self
            .store
            .timers
            .iter()
            .filter(|t| t.state(now) == State::Finished && !t.notified)
            .cloned()
            .collect();
        if due.is_empty() || !self.leader.acquire(APP_ID) {
            return Task::none();
        }
        self.change(|timers, _| {
            for t in timers
                .iter_mut()
                .filter(|t| due.iter().any(|d| d.id == t.id))
            {
                t.notified = true;
            }
        });
        for t in &due {
            tracing::info!(name = t.name, "timer finished");
        }

        if self.config.sound {
            let limit = (!self.config.ring_until_dismissed)
                .then(|| Duration::from_secs(self.config.ring_secs.max(1)));
            self.alarm = Some(sound::ring(self.config.sound_file.clone(), limit));
        }
        if !self.config.notify {
            return Task::none();
        }
        Task::batch(due.into_iter().map(|t| {
            let text = alert::Text {
                summary: fl!("ready", name = display_name(&t)),
                body: fl!(
                    "ready-body",
                    duration = duration_label(total_secs(&t)),
                    time = time_of_day(t.end_ms)
                ),
                snooze: fl!("plus-minutes", minutes = 1),
                dismiss: fl!("dismiss"),
            };
            let id = t.id;
            cosmic::task::future(async move { Message::Alert(id, alert::show(text).await) })
        }))
    }

    /// Stops the sound once no finished timer is left (dismissed or snoozed anywhere), and
    /// refreshes the cached panel ring.
    fn after_change(&mut self) {
        if self.alarm.is_some() && model::finished(&self.store.timers, self.now).is_empty() {
            self.alarm = None;
        }
        if let Panel::Running { percent, .. } = model::panel(&self.store.timers, self.now)
            && self.ring.as_ref().map(|(p, _)| *p) != Some(percent)
        {
            self.ring = Some((percent, ring::handle(percent)));
        }
    }

    fn view_timers(&self) -> Element<'_, Message> {
        let now = self.now;
        let active = model::active(&self.store.timers, now);
        let finished = model::finished(&self.store.timers, now);
        let running = active.iter().filter(|t| t.paused_ms.is_none()).count();

        let status = if !finished.is_empty() {
            Some(fl!("status-finished", count = finished.len()))
        } else if running > 0 {
            Some(fl!("status-running", count = running))
        } else {
            None
        };
        let mut title = widget::Column::new().push(text::heading(fl!("app-title")));
        if let Some(status) = status {
            title = title.push(text::caption(status));
        }
        let header = widget::Row::new()
            .push(title.width(Length::Fill))
            .push(icon_button("emblem-system-symbolic").on_press(Message::OpenSettings))
            .align_y(Alignment::Center);

        let mut col = widget::Column::new()
            .padding([8, 0])
            .push(padded_control(header));
        for t in &finished {
            col = col.push(padded_control(finished_banner(t)));
        }

        let entry = model::parse(&self.input);
        let mut input = widget::Column::new()
            .push(
                widget::text_input(fl!("entry-hint"), self.input.as_str())
                    .leading_icon(icon::from_name("alarm-symbolic").size(16).icon().into())
                    .on_input(Message::Input)
                    .on_submit(|_| Message::Submit),
            )
            .spacing(4);
        if !self.input.trim().is_empty() {
            input = input.push(text::caption(match &entry {
                Some(e) => fl!(
                    "entry-preview",
                    name = if e.name.is_empty() {
                        duration_label(e.secs)
                    } else {
                        e.name.clone()
                    },
                    duration = model::clock(i64::try_from(e.secs).unwrap_or(0) * 1000)
                ),
                None => fl!("entry-invalid"),
            }));
        }
        col = col.push(padded_control(input));
        if !self.config.presets.is_empty() {
            col = col
                .push(padded_control(group_heading(fl!("quick-start"))))
                .push(padded_control(self.preset_grid()));
        }

        let mut running_heading = widget::Row::new()
            .push(group_heading(fl!("running")).width(Length::Fill))
            .align_y(Alignment::Center);
        if active.len() > 1 {
            running_heading =
                running_heading.push(button::link(fl!("stop-all")).on_press(Message::StopAll));
        }
        col = col.push(padded_control(running_heading));

        if active.is_empty() {
            col = col.push(padded_control(
                widget::container(text::caption(fl!("no-timers")))
                    .center_x(Length::Fill)
                    .padding([8, 0]),
            ));
        } else {
            let list = active.into_iter().fold(widget::Column::new(), |col, t| {
                col.push(padded_control(timer_row(t, now)))
            });
            col = col.push(
                widget::container(widget::scrollable(list).height(Length::Shrink))
                    .max_height(LIST_MAX_HEIGHT),
            );
        }
        col.into()
    }

    fn preset_grid(&self) -> Element<'_, Message> {
        let tiles: Vec<Element<'_, Message>> = self
            .config
            .presets
            .iter()
            .enumerate()
            .map(|(index, preset)| {
                tile(
                    widget::Column::new()
                        .push(one_line(
                            text::body(preset.name.as_str()).font(cosmic::font::semibold()),
                        ))
                        .push(text::caption(duration_label(preset.secs)))
                        .align_x(Alignment::Center)
                        .into(),
                    Message::StartPreset(index),
                )
            })
            .collect();

        let mut grid = widget::Column::new().spacing(6);
        let mut iter = tiles.into_iter().peekable();
        while iter.peek().is_some() {
            let mut row = widget::Row::new().spacing(6);
            for _ in 0..PRESET_COLUMNS {
                row = match iter.next() {
                    Some(tile) => row.push(tile),
                    None => row.push(widget::space::horizontal()),
                };
            }
            grid = grid.push(row);
        }
        grid.into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
        let spacing = cosmic::theme::spacing();
        let header = widget::Row::new()
            .push(icon_button("go-previous-symbolic").on_press(Message::CloseSettings))
            .push(text::heading(fl!("settings")))
            .spacing(8)
            .align_y(Alignment::Center);

        let presets =
            self.config.presets.iter().enumerate().fold(
                widget::Column::new(),
                |col, (index, preset)| {
                    col.push(
                        widget::Row::new()
                            .push(one_line(text::body(preset.name.as_str())).width(Length::Fill))
                            .push(text::caption(duration_label(preset.secs)))
                            .push(icon_button("go-up-symbolic").on_press_maybe(
                                (index > 0).then_some(Message::MovePresetUp(index)),
                            ))
                            .push(
                                icon_button("edit-delete-symbolic")
                                    .on_press(Message::RemovePreset(index)),
                            )
                            .spacing(4)
                            .align_y(Alignment::Center),
                    )
                },
            );
        let valid = model::parse(&self.preset_time).is_some();
        let add = widget::Row::new()
            .push(
                widget::text_input(fl!("preset-name"), self.preset_name.as_str())
                    .on_input(Message::PresetName)
                    .on_submit(|_| Message::AddPreset)
                    .width(Length::FillPortion(3)),
            )
            .push(
                widget::text_input(fl!("preset-time"), self.preset_time.as_str())
                    .on_input(Message::PresetTime)
                    .on_submit(|_| Message::AddPreset)
                    .width(Length::FillPortion(2)),
            )
            .push(button::standard(fl!("add")).on_press_maybe(valid.then_some(Message::AddPreset)))
            .spacing(spacing.space_xxs)
            .align_y(Alignment::Center);

        let body = widget::Column::new()
            .push(header)
            .push(group_heading(fl!("presets")))
            .push(presets)
            .push(add)
            .push(group_heading(fl!("when-finished")))
            .push(toggle_row(
                fl!("notify"),
                Some(fl!("notify-hint")),
                self.config.notify,
                Some(Message::SetNotify),
            ))
            .push(toggle_row(
                fl!("sound"),
                Some(if self.config.ring_until_dismissed {
                    fl!("sound-hint-until-dismissed")
                } else {
                    fl!("sound-hint", seconds = self.config.ring_secs)
                }),
                self.config.sound,
                Some(Message::SetSound),
            ))
            .push(toggle_row(
                fl!("ring-until-dismissed"),
                None,
                self.config.ring_until_dismissed,
                self.config.sound.then_some(Message::SetRingUntilDismissed),
            ))
            .push(group_heading(fl!("timers")))
            .push(toggle_row(
                fl!("keep-timers"),
                Some(fl!("keep-timers-hint")),
                self.config.keep_timers,
                Some(Message::SetKeepTimers),
            ))
            .spacing(spacing.space_xs);

        widget::Column::new()
            .padding([8, 0])
            .push(padded_control(body))
            .into()
    }
}

fn load_state() -> (Timers, Option<cosmic_config::Config>) {
    let ctx = cosmic_config::Config::new_state(APP_ID, Timers::VERSION)
        .inspect_err(|err| tracing::error!(%err, "cannot open timer state"))
        .ok();
    let store = ctx
        .as_ref()
        .map(|ctx| {
            Timers::get_entry(ctx).unwrap_or_else(|(errors, store)| {
                for err in errors.iter().filter(|e| e.is_err()) {
                    tracing::error!(%err, "error loading timers");
                }
                store
            })
        })
        .unwrap_or_default();
    (store, ctx)
}

fn for_id(timers: &mut [Timer], id: u64, f: impl FnOnce(&mut Timer)) {
    if let Some(t) = timers.iter_mut().find(|t| t.id == id) {
        f(t);
    }
}

/// One running or paused timer: ring, name, what it is, time left, pause/resume, remove.
fn timer_row(t: &Timer, now: i64) -> Element<'_, Message> {
    let paused = t.paused_ms.is_some();
    let detail = if paused {
        fl!("row-paused", duration = duration_label(total_secs(t)))
    } else {
        fl!(
            "row-running",
            duration = duration_label(total_secs(t)),
            time = time_of_day(t.end_ms)
        )
    };
    let alpha = if paused { 0.5 } else { 1.0 };
    let ring = widget::icon(ring::handle(t.percent_left(now)))
        .class(cosmic::theme::Svg::Custom(Rc::new(move |theme| {
            let mut color: Color = theme.cosmic().accent_color().into();
            color.a *= alpha;
            cosmic::iced::widget::svg::Style { color: Some(color) }
        })))
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0));
    let dim = |t: cosmic::widget::Text<'static, cosmic::Theme>| {
        if paused { t.class(muted_text()) } else { t }
    };
    let (toggle_icon, toggle_msg) = if paused {
        ("media-playback-start-symbolic", Message::Resume(t.id))
    } else {
        ("media-playback-pause-symbolic", Message::Pause(t.id))
    };
    widget::Row::new()
        .push(ring)
        .push(
            widget::Column::new()
                .push(dim(one_line(text::body(display_name(t)))))
                .push(one_line(text::caption(detail)).class(muted_text()))
                .width(Length::Fill),
        )
        .push(dim(text::title4(model::clock(t.left_ms(now)))))
        .push(icon_button(toggle_icon).on_press(toggle_msg))
        .push(icon_button("window-close-symbolic").on_press(Message::Remove(t.id)))
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

/// A finished timer: an accent banner with snooze buttons and Dismiss.
fn finished_banner(t: &Timer) -> Element<'_, Message> {
    let info = widget::Row::new()
        .push(icon::from_name("alarm-symbolic").size(24).icon())
        .push(
            widget::Column::new()
                .push(one_line(
                    text::body(fl!("ready", name = display_name(t))).font(cosmic::font::semibold()),
                ))
                .push(one_line(text::caption(fl!(
                    "ready-body",
                    duration = duration_label(total_secs(t)),
                    time = time_of_day(t.end_ms)
                ))))
                .width(Length::Fill),
        )
        .spacing(12)
        .align_y(Alignment::Center);
    let buttons = widget::Row::new()
        .push(widget::space::horizontal())
        .push(
            button::standard(fl!("plus-minutes", minutes = 1)).on_press(Message::Snooze(t.id, 60)),
        )
        .push(
            button::standard(fl!("plus-minutes", minutes = 5)).on_press(Message::Snooze(t.id, 300)),
        )
        .push(button::standard(fl!("dismiss")).on_press(Message::Remove(t.id)))
        .spacing(6);
    widget::container(widget::Column::new().push(info).push(buttons).spacing(10))
        .padding(12)
        .width(Length::Fill)
        .class(cosmic::theme::Container::custom(|theme| {
            let accent = &theme.cosmic().accent_button;
            widget::container::Style {
                background: Some(Color::from(accent.base).into()),
                text_color: Some(accent.on.into()),
                icon_color: Some(accent.on.into()),
                border: cosmic::iced::Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }))
        .into()
}

/// A quick-start tile: the button colours with rounded corners.
fn tile(content: Element<'_, Message>, on_press: Message) -> Element<'_, Message> {
    let style = |theme: &cosmic::Theme, pick: fn(&cosmic::cosmic_theme::Component) -> Color| {
        let component = &theme.cosmic().button;
        button::Style {
            background: Some(pick(component).into()),
            border_radius: TILE_RADIUS.into(),
            text_color: Some(component.on.into()),
            icon_color: Some(component.on.into()),
            ..button::Style::new()
        }
    };
    let class = cosmic::theme::Button::Custom {
        active: Box::new(move |_, theme| style(theme, |c| c.base.into())),
        disabled: Box::new(move |theme| style(theme, |c| c.base.into())),
        hovered: Box::new(move |_, theme| style(theme, |c| c.hover.into())),
        pressed: Box::new(move |_, theme| style(theme, |c| c.pressed.into())),
    };
    button::custom(widget::container(content).center_x(Length::Fill))
        .class(class)
        .padding([8, 4])
        .width(Length::Fill)
        .height(Length::Fixed(54.0))
        .on_press(on_press)
        .into()
}

fn toggle_row<'a>(
    label: String,
    hint: Option<String>,
    on: bool,
    msg: Option<fn(bool) -> Message>,
) -> Element<'a, Message> {
    let mut text_col = widget::Column::new().push(text::body(label));
    if let Some(hint) = hint {
        text_col = text_col.push(text::caption(hint).class(muted_text()));
    }
    widget::Row::new()
        .push(text_col.width(Length::Fill))
        .push(widget::toggler(on).on_toggle_maybe(msg))
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

fn group_heading<'a>(label: String) -> cosmic::widget::Text<'a, cosmic::Theme> {
    text::caption_heading(label).class(muted_text())
}

fn one_line<'a>(
    t: cosmic::widget::Text<'a, cosmic::Theme>,
) -> cosmic::widget::Text<'a, cosmic::Theme> {
    t.wrapping(Wrapping::None)
        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
}

/// A themed or generated symbolic SVG in the panel's foreground colour.
fn panel_svg(handle: icon::Handle, size: f32) -> Element<'static, Message> {
    widget::icon(handle)
        .class(cosmic::theme::Svg::Custom(Rc::new(|theme| {
            cosmic::iced::widget::svg::Style {
                color: Some(on_panel(theme)),
            }
        })))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

/// The panel's foreground colour, as used for symbolic applet icons.
fn on_panel(theme: &cosmic::Theme) -> Color {
    theme.cosmic().background(theme.transparent).on.into()
}

fn muted_text() -> cosmic::theme::Text {
    let mut color: Color = cosmic::theme::active().cosmic().on_bg_color().into();
    color.a = 0.65;
    cosmic::theme::Text::Color(color)
}

fn display_name(t: &Timer) -> String {
    if t.name.is_empty() {
        duration_label(total_secs(t))
    } else {
        t.name.clone()
    }
}

fn total_secs(t: &Timer) -> u64 {
    u64::try_from(t.total_ms / 1000).unwrap_or(0)
}

/// "4 min", "1 h 30 min", "45 s", "2 min 30 s".
fn duration_label(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    match (h, m, s) {
        (0, 0, s) => fl!("dur-s", s = s),
        (0, m, 0) => fl!("dur-m", m = m),
        (0, m, s) => fl!("dur-m-s", m = m, s = s),
        (h, 0, _) => fl!("dur-h", h = h),
        (h, m, _) => fl!("dur-h-m", h = h, m = m),
    }
}

/// The panel's time: minutes and seconds near the end, whole minutes (rounded up) before.
fn panel_time(left_ms: i64) -> String {
    if left_ms < PANEL_SECONDS_BELOW {
        return model::clock(left_ms);
    }
    let minutes = u64::try_from((left_ms + 59_999) / 60_000).unwrap_or(0);
    if minutes < 60 {
        fl!("panel-minutes", m = minutes)
    } else {
        let hours = minutes / 60;
        fl!("panel-hours", h = hours, m = format!("{:02}", minutes % 60))
    }
}

fn time_of_day(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(duration_label(240), "4 min");
        assert_eq!(duration_label(45), "45 s");
        assert_eq!(duration_label(150), "2 min 30 s");
        assert_eq!(duration_label(3600), "1 h");
        assert_eq!(duration_label(5400), "1 h 30 min");
    }

    #[test]
    fn panel_times() {
        assert_eq!(panel_time(521_000), "8:41");
        assert_eq!(panel_time(10 * 60_000), "10 min");
        assert_eq!(panel_time(37 * 60_000 + 1), "38 min");
        assert_eq!(panel_time(65 * 60_000), "1 h 05");
    }
}
