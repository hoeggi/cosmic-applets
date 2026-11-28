// SPDX-License-Identifier: GPL-3.0-only

// From `github.com/lethevimlet/cosmic-applets`, `cosmic-applet-hot-corner/src/corner.rs` at
// `83ec86c` (2026-08-30), GPL-3.0-only. Changes are marked `overview-applet:`:
// - only the output named by the caller gets a corner (one applet instance per output);
// - the corner is the one the caller asks for, not always top-left;
// - the caller can pause the corner (fullscreen window) and stop it (hot corner switched off,
//   applet moved out of the corner); stopping drops the connection and with it the surface.

//! Hot corner monitor.
//!
//! Creates a tiny, fully transparent layer-shell surface anchored to the
//! top-left corner of every output, stacked above panels (overlay layer,
//! ignoring exclusive zones), and reports pointer-enter events which the
//! applet turns into "show the workspaces view".
//!
//! The monitor runs on its own wayland connection so that it is completely
//! isolated from the applet's main window connection.

// overview-applet: lints in verbatim upstream code.
#![allow(dead_code, clippy::useless_conversion, clippy::collapsible_if)]
use std::os::fd::AsFd;
use std::{
    env,
    hash::{Hash, Hasher},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use cosmic::iced::{
    Subscription,
    futures::{SinkExt, StreamExt, channel::mpsc},
    stream,
};
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_output, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool,
    wl_surface,
};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1,
    zwlr_layer_surface_v1::{self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};

/// Events produced by the hot corner monitor.
#[derive(Debug, Clone)]
pub enum Event {
    /// The pointer entered the hot corner.
    Triggered,
    /// The monitor could not run or lost its connection.
    Errored(String),
}

/// Size of the corner hit box, in logical pixels.
const CORNER_SIZE: i32 = 4;

/// Layer-shell namespace of the corner surfaces.
const NAMESPACE: &str = "hot-corner";

/// A trigger which follows a previous trigger within this window is ignored.
const COOLDOWN: Duration = Duration::from_millis(400);

/// Enters of a corner surface within this window after its creation are
/// ignored. Sessions start with the cursor placed on the top-left corner,
/// and the compositor delivers an enter event as soon as the corner surface
/// is mapped under it, which would otherwise show the workspaces view on
/// login.
const STARTUP_GRACE: Duration = Duration::from_secs(1);

// overview-applet: which corner, and on which output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
}

impl Corner {
    fn anchor(self) -> Anchor {
        match self {
            Corner::TopLeft => Anchor::Top | Anchor::Left,
            Corner::TopRight => Anchor::Top | Anchor::Right,
            Corner::BottomLeft => Anchor::Bottom | Anchor::Left,
        }
    }
}

// overview-applet: shared with the applet. `paused` swallows triggers while the surface stays;
// `stop` ends the thread.
#[derive(Debug, Default)]
pub struct Control {
    pub paused: AtomicBool,
    stop: AtomicBool,
    /// How long the pointer has to stay in the corner, in milliseconds (0: at once). Read on
    /// every enter, so a change applies without restarting the monitor.
    pub delay_ms: AtomicU32,
}

// overview-applet: the subscription's identity. A new `generation` starts a new monitor; the
// previous one is stopped by the caller (`Control::stop`).
#[derive(Debug, Clone)]
pub struct Params {
    pub generation: u64,
    pub corner: Corner,
    /// The output's name (`COSMIC_PANEL_OUTPUT`); `None`: every output.
    pub output: Option<String>,
    pub control: Arc<Control>,
}

impl Hash for Params {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.generation.hash(state);
        self.corner.hash(state);
        self.output.hash(state);
    }
}

impl Control {
    // overview-applet: ends the monitor thread within one poll interval.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// How often the monitor thread checks `Control::stop` while idle.
// overview-applet
const POLL_INTERVAL: Duration = Duration::from_millis(250);

/// Subscription which runs the hot corner monitor for the lifetime of the applet.
// overview-applet: takes `Params`; one subscription per generation.
pub fn subscription(params: Params) -> Subscription<Event> {
    Subscription::run_with(params, |params| {
        let params = params.clone();
        stream::channel(16, |mut output: mpsc::Sender<Event>| async move {
            let (tx, mut rx) = mpsc::unbounded();
            thread::spawn(move || corner_thread(tx, params));
            while let Some(event) = rx.next().await {
                let _ = output.send(event).await;
            }

            // Park the stream instead of letting it finish, so that the
            // subscription is never restarted once the monitor has stopped.
            cosmic::iced::futures::future::pending::<()>().await;
        })
    })
}

/// Connect to the compositor.
///
/// Only display sockets are used. `WAYLAND_SOCKET` and
/// `X_PRIVILEGED_WAYLAND_SOCKET` are deliberately ignored because their file
/// descriptors are owned by the other wayland connections of this process.
fn connect() -> Result<Connection, String> {
    let runtime_dir =
        env::var("XDG_RUNTIME_DIR").map_err(|why| format!("XDG_RUNTIME_DIR is not set: {why}"))?;

    // Preferred: the display socket named in the environment. Works for
    // session processes and for panel-spawned applets, which receive
    // WAYLAND_DISPLAY because of X-HostWaylandDisplay.
    if let Ok(display) = env::var("WAYLAND_DISPLAY") {
        let path = if display.starts_with('/') {
            std::path::PathBuf::from(display)
        } else {
            std::path::PathBuf::from(&runtime_dir).join(display)
        };

        if let Ok(stream) = std::os::unix::net::UnixStream::connect(&path) {
            return Connection::from_socket(stream)
                .map_err(|why| format!("failed to connect to wayland: {why}"));
        }
    }

    // Flatpak sandboxes expose the compositor through their own socket
    // name, which may differ from the host's WAYLAND_DISPLAY.
    for name in ["wayland-0", "wayland-1"] {
        let path = std::path::PathBuf::from(&runtime_dir).join(name);
        if let Ok(stream) = std::os::unix::net::UnixStream::connect(&path) {
            return Connection::from_socket(stream)
                .map_err(|why| format!("failed to connect to wayland: {why}"));
        }
    }

    if env::var_os("WAYLAND_SOCKET").is_some() {
        return Err("no usable wayland display socket was found".to_owned());
    }

    Connection::connect_to_env().map_err(|why| format!("failed to connect to wayland: {why}"))
}

fn corner_thread(tx: mpsc::UnboundedSender<Event>, params: Params) {
    let connection = match connect() {
        Ok(connection) => connection,
        Err(why) => {
            let _ = tx.unbounded_send(Event::Errored(why));
            return;
        }
    };

    let mut queue = connection.new_event_queue();
    let qh = queue.handle();
    let mut state = CornerState {
        qh: qh.clone(),
        registry: connection.display().get_registry(&qh, ()),
        compositor: None,
        shm: None,
        layer_shell: None,
        seat: None,
        pointer: None,
        pending_outputs: Vec::new(),
        outputs: Vec::new(),
        last_trigger: None,
        pending_trigger: None,
        tx,
        corner: params.corner,
        target_output: params.output.clone(),
        control: params.control.clone(),
    };

    if let Err(why) = queue.roundtrip(&mut state) {
        let _ = state
            .tx
            .unbounded_send(Event::Errored(format!("initial roundtrip failed: {why}")));
        return;
    }

    if state.layer_shell.is_none() {
        let _ = state.tx.unbounded_send(Event::Errored(
            "the compositor does not support the wlr layer shell protocol".to_owned(),
        ));
        return;
    }

    tracing::debug!("hot corner monitor started");

    // overview-applet: poll with a timeout instead of `blocking_dispatch`, so `stop` is seen.
    loop {
        if params.control.stop.load(Ordering::Relaxed) {
            tracing::debug!("hot corner monitor stopped");
            break;
        }
        if let Err(why) = dispatch_with_timeout(&connection, &mut queue, &mut state) {
            let _ = state
                .tx
                .unbounded_send(Event::Errored(format!("wayland connection lost: {why}")));
            break;
        }
    }
}

// overview-applet: one round of reading and dispatching events, waiting at most POLL_INTERVAL.
fn dispatch_with_timeout(
    connection: &Connection,
    queue: &mut wayland_client::EventQueue<CornerState>,
    state: &mut CornerState,
) -> Result<(), String> {
    queue.dispatch_pending(state).map_err(|e| e.to_string())?;
    connection.flush().map_err(|e| e.to_string())?;
    // overview-applet: wake up in time for a pending delayed trigger.
    let wait = state
        .pending_trigger
        .map(|deadline| deadline.saturating_duration_since(Instant::now()))
        .map_or(POLL_INTERVAL, |left| left.min(POLL_INTERVAL));
    if let Some(guard) = queue.prepare_read() {
        let readable = {
            let fd = guard.connection_fd();
            let mut fds = [rustix::event::PollFd::new(
                &fd,
                rustix::event::PollFlags::IN,
            )];
            let timeout = rustix::event::Timespec {
                tv_sec: 0,
                tv_nsec: wait.as_nanos() as _,
            };
            match rustix::event::poll(&mut fds, Some(&timeout)) {
                Ok(n) => n > 0,
                Err(rustix::io::Errno::INTR) => false,
                Err(e) => return Err(e.to_string()),
            }
        };
        if readable {
            match guard.read() {
                Ok(_) => {}
                Err(wayland_client::backend::WaylandError::Io(e))
                    if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.to_string()),
            }
        }
    }
    queue.dispatch_pending(state).map_err(|e| e.to_string())?;
    // overview-applet: the pointer stayed in the corner for the whole delay.
    if state
        .pending_trigger
        .is_some_and(|deadline| Instant::now() >= deadline)
    {
        state.pending_trigger = None;
        state.trigger();
    }
    Ok(())
}

struct OutputCorner {
    global_name: u32,
    surface: wl_surface::WlSurface,
    layer_surface: ZwlrLayerSurfaceV1,
    buffer: wl_buffer::WlBuffer,
    configured: bool,
    /// When the corner surface was created; used for the startup grace.
    created: Instant,
}

struct CornerState {
    qh: QueueHandle<Self>,
    registry: wl_registry::WlRegistry,
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    /// Outputs waiting for the required globals to appear.
    // overview-applet: bound right away (with their name, once known) to pick the target.
    pending_outputs: Vec<PendingOutput>,
    outputs: Vec<OutputCorner>,
    last_trigger: Option<Instant>,
    // overview-applet: when a delayed trigger fires, unless the pointer leaves first.
    pending_trigger: Option<Instant>,
    tx: mpsc::UnboundedSender<Event>,
    // overview-applet
    corner: Corner,
    target_output: Option<String>,
    control: Arc<Control>,
}

// overview-applet: an output whose name may not be known yet.
struct PendingOutput {
    global_name: u32,
    output: wl_output::WlOutput,
    name: Option<String>,
    /// Version 4+ sends `name`; older outputs are only used without a target.
    has_name_event: bool,
}

impl CornerState {
    /// Attempt to create corners for outputs that are still pending.
    fn try_create_corners(&mut self) {
        let Some(compositor) = self.compositor.clone() else {
            return;
        };
        let Some(shm) = self.shm.clone() else {
            return;
        };
        let Some(layer_shell) = self.layer_shell.clone() else {
            return;
        };

        // overview-applet: only the target output, once its name is known.
        let pending = std::mem::take(&mut self.pending_outputs);
        for pending_output in pending {
            let ready = match (&self.target_output, &pending_output.name) {
                (None, _) => true,
                (Some(target), Some(name)) => {
                    if target != name {
                        // Not ours; keep it out of the pending list for good.
                        continue;
                    }
                    true
                }
                (Some(_), None) => !pending_output.has_name_event,
            };
            if !ready {
                self.pending_outputs.push(pending_output);
                continue;
            }
            if self.target_output.is_some() && pending_output.name.is_none() {
                // Without a name event the output can't be matched.
                continue;
            }
            let name = pending_output.global_name;
            if let Err(why) =
                self.create_corner(name, pending_output.output, &compositor, &shm, &layer_shell)
            {
                tracing::warn!("failed to create hot corner on output {name}: {why}");
            }
        }
    }

    fn create_corner(
        &mut self,
        global_name: u32,
        // overview-applet: bound in the registry handler.
        output: wl_output::WlOutput,
        compositor: &wl_compositor::WlCompositor,
        shm: &wl_shm::WlShm,
        layer_shell: &zwlr_layer_shell_v1::ZwlrLayerShellV1,
    ) -> Result<(), String> {
        let surface = compositor.create_surface(&self.qh, ());
        let buffer = create_buffer(shm, &self.qh)?;

        let layer_surface = layer_shell.get_layer_surface(
            &surface,
            Some(&output),
            zwlr_layer_shell_v1::Layer::Overlay,
            NAMESPACE.to_owned(),
            &self.qh,
            (),
        );

        // overview-applet: the requested corner.
        layer_surface.set_anchor(self.corner.anchor());
        layer_surface.set_size(CORNER_SIZE as u32, CORNER_SIZE as u32);
        // -1 = ignore the exclusive zones of other layer surfaces (panels, the
        // dock), so that the corner sits at the very edge of the output.
        layer_surface.set_exclusive_zone(-1);
        layer_surface.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer_surface.set_margin(0, 0, 0, 0);
        // Initial commit without a buffer, as required by the protocol.
        surface.commit();

        self.outputs.push(OutputCorner {
            global_name,
            surface,
            layer_surface,
            buffer,
            configured: false,
            created: Instant::now(),
        });

        tracing::debug!("hot corner surface created");
        Ok(())
    }

    fn trigger(&mut self) {
        // overview-applet: paused while a fullscreen window covers this output.
        if self.control.paused.load(Ordering::Relaxed) {
            tracing::debug!("hot corner paused, trigger ignored");
            return;
        }
        let now = Instant::now();
        let cooled_down = self
            .last_trigger
            .is_none_or(|last| now.duration_since(last) >= COOLDOWN);

        if cooled_down {
            self.last_trigger = Some(now);
            tracing::debug!("hot corner triggered");
            let _ = self.tx.unbounded_send(Event::Triggered);
        }
    }
}

/// A small fully transparent ARGB buffer for the corner surface.
fn create_buffer(
    shm: &wl_shm::WlShm,
    qh: &QueueHandle<CornerState>,
) -> Result<wl_buffer::WlBuffer, String> {
    let stride = CORNER_SIZE * 4;
    let size = stride * CORNER_SIZE;

    let fd = rustix::fs::memfd_create(c"cosmic-applet-hot-corner", rustix::fs::MemfdFlags::empty())
        .map_err(|why| format!("failed to create the shared memory file: {why}"))?;

    rustix::fs::ftruncate(&fd, size as u64)
        .map_err(|why| format!("failed to size the shared memory file: {why}"))?;

    let pool = shm.create_pool(fd.as_fd(), size, qh, ());
    Ok(pool.create_buffer(
        0,
        CORNER_SIZE,
        CORNER_SIZE,
        stride,
        wl_shm::Format::Argb8888.into(),
        qh,
        (),
    ))
}

impl Dispatch<wl_registry::WlRegistry, ()> for CornerState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind(name, version.min(4), &state.qh, ()));
                }
                "wl_shm" => {
                    state.shm = Some(registry.bind(name, version.min(1), &state.qh, ()));
                }
                "zwlr_layer_shell_v1" => {
                    state.layer_shell = Some(registry.bind(name, version.min(4), &state.qh, ()));
                }
                "wl_seat" => {
                    if state.seat.is_none() {
                        state.seat = Some(registry.bind(name, version.min(7), &state.qh, ()));
                    }
                }
                "wl_output" => {
                    // overview-applet: bind now (v4 for the name event) to match the target.
                    let output = registry.bind(name, version.min(4), &state.qh, name);
                    state.pending_outputs.push(PendingOutput {
                        global_name: name,
                        output,
                        name: None,
                        has_name_event: version >= 4,
                    });
                }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => {
                state.pending_outputs.retain(|p| p.global_name != name);
                if let Some(pos) = state
                    .outputs
                    .iter()
                    .position(|corner| corner.global_name == name)
                {
                    let corner = state.outputs.remove(pos);
                    corner.layer_surface.destroy();
                    corner.surface.destroy();
                    corner.buffer.destroy();
                }
            }
            _ => {}
        }

        state.try_create_corners();
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for CornerState {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities } = event {
            let has_pointer = match capabilities {
                WEnum::Value(caps) => caps.contains(wl_seat::Capability::Pointer),
                WEnum::Unknown(_) => false,
            };

            if has_pointer && state.pointer.is_none() {
                state.pointer = Some(seat.get_pointer(qh, ()));
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for CornerState {
    fn event(
        state: &mut Self,
        _pointer: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // overview-applet: matched by reference so `Leave` can be checked below.
        if let wl_pointer::Event::Enter { surface, .. } = &event {
            if let Some(corner) = state
                .outputs
                .iter()
                .find(|corner| corner.surface == *surface)
            {
                if corner.created.elapsed() >= STARTUP_GRACE {
                    // overview-applet: with a delay, trigger only if the pointer stays.
                    let delay = state.control.delay_ms.load(Ordering::Relaxed);
                    if delay == 0 {
                        state.trigger();
                    } else {
                        state.pending_trigger =
                            Some(Instant::now() + Duration::from_millis(delay.into()));
                    }
                }
            }
        }
        // overview-applet: leaving the corner cancels a delayed trigger.
        if let wl_pointer::Event::Leave { .. } = event {
            state.pending_trigger = None;
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for CornerState {
    fn event(
        state: &mut Self,
        layer_surface: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, .. } => {
                layer_surface.ack_configure(serial);

                if let Some(corner) = state
                    .outputs
                    .iter_mut()
                    .find(|corner| corner.layer_surface == *layer_surface)
                {
                    if !corner.configured {
                        corner.configured = true;
                        corner.surface.attach(Some(&corner.buffer), 0, 0);
                        corner.surface.damage_buffer(0, 0, CORNER_SIZE, CORNER_SIZE);
                    }
                    corner.surface.commit();
                }
            }
            zwlr_layer_surface_v1::Event::Closed => {
                if let Some(pos) = state
                    .outputs
                    .iter()
                    .position(|corner| corner.layer_surface == *layer_surface)
                {
                    let corner = state.outputs.remove(pos);
                    corner.surface.destroy();
                    corner.buffer.destroy();
                }
            }
            _ => {}
        }
    }
}

// Interfaces without events (or with events that are not needed).

impl Dispatch<wl_compositor::WlCompositor, ()> for CornerState {
    fn event(
        _: &mut Self,
        _: &wl_compositor::WlCompositor,
        _: wl_compositor::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm::WlShm, ()> for CornerState {
    fn event(
        _: &mut Self,
        _: &wl_shm::WlShm,
        _: wl_shm::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm_pool::WlShmPool, ()> for CornerState {
    fn event(
        _: &mut Self,
        _: &wl_shm_pool::WlShmPool,
        _: wl_shm_pool::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for CornerState {
    fn event(
        _: &mut Self,
        _: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for CornerState {
    fn event(
        _: &mut Self,
        _: &wl_surface::WlSurface,
        _: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

// overview-applet: records the output's name and retries corner creation.
impl Dispatch<wl_output::WlOutput, u32> for CornerState {
    fn event(
        state: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        global_name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_output::Event::Name { name } => {
                if let Some(pending) = state
                    .pending_outputs
                    .iter_mut()
                    .find(|p| p.global_name == *global_name)
                {
                    pending.name = Some(name);
                }
            }
            wl_output::Event::Done => state.try_create_corners(),
            _ => {}
        }
    }
}

impl Dispatch<zwlr_layer_shell_v1::ZwlrLayerShellV1, ()> for CornerState {
    fn event(
        _: &mut Self,
        _: &zwlr_layer_shell_v1::ZwlrLayerShellV1,
        _: zwlr_layer_shell_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
