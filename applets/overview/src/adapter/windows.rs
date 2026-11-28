// SPDX-License-Identifier: GPL-3.0-only

//! Our view of upstream's toplevel updates: the window list, and whether a fullscreen window
//! covers a given output (to pause the hot corner there).

use cosmic::cctk::{
    cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::State,
    sctk::reexports::calloop,
    toplevel_info::ToplevelInfo,
    wayland_client::protocol::wl_output::WlOutput,
    wayland_protocols::ext::{
        foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
        workspace::v1::client::ext_workspace_handle_v1::ExtWorkspaceHandleV1,
    },
};
use cosmic::desktop::{
    self, DesktopEntryCache, DesktopLookupContext, DesktopResolveOptions, IconSourceExt, fde,
};
use cosmic::widget::icon;
use std::collections::HashMap;

use crate::upstream::wayland_subscription::{
    OutputUpdate, ToplevelRequest, ToplevelUpdate, WaylandRequest, WaylandUpdate,
};

pub use crate::upstream::wayland_subscription::wayland_subscription as subscription;

/// One row of the window list.
#[derive(Debug, Clone)]
pub struct Row {
    pub handle: ExtForeignToplevelHandleV1,
    pub title: String,
    pub app_name: String,
    pub icon: icon::Handle,
    pub active: bool,
    pub minimized: bool,
    /// On a workspace shown right now (on any output).
    pub current: bool,
}

/// The app name and icon for an app ID, resolved once.
#[derive(Debug, Clone)]
struct AppInfo {
    name: String,
    icon: icon::Handle,
}

pub struct Model {
    requests: Option<calloop::channel::Sender<WaylandRequest>>,
    /// In the order the compositor announced them.
    toplevels: Vec<ToplevelInfo>,
    outputs: HashMap<WlOutput, Option<String>>,
    active_workspaces: Vec<ExtWorkspaceHandleV1>,
    desktop_cache: DesktopEntryCache,
    apps: HashMap<String, AppInfo>,
    /// Upstream's handler thread ended; the list is no longer live.
    pub finished: bool,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            requests: None,
            toplevels: Vec::new(),
            outputs: HashMap::new(),
            active_workspaces: Vec::new(),
            desktop_cache: DesktopEntryCache::new(fde::get_languages_from_env()),
            apps: HashMap::new(),
            finished: false,
        }
    }
}

impl Model {
    pub fn update(&mut self, update: WaylandUpdate) {
        match update {
            WaylandUpdate::Init(tx) => self.requests = Some(tx),
            WaylandUpdate::Finished => self.finished = true,
            WaylandUpdate::Toplevel(ToplevelUpdate::Add(info)) => {
                self.resolve_app(&info);
                self.toplevels.push(info);
            }
            WaylandUpdate::Toplevel(ToplevelUpdate::Update(info)) => {
                self.resolve_app(&info);
                match self
                    .toplevels
                    .iter_mut()
                    .find(|t| t.foreign_toplevel == info.foreign_toplevel)
                {
                    Some(existing) => *existing = info,
                    None => self.toplevels.push(info),
                }
            }
            WaylandUpdate::Toplevel(ToplevelUpdate::Remove(handle)) => {
                self.toplevels.retain(|t| t.foreign_toplevel != handle);
            }
            WaylandUpdate::Workspace(active) => self.active_workspaces = active,
            WaylandUpdate::Output(OutputUpdate::Add(output, info))
            | WaylandUpdate::Output(OutputUpdate::Update(output, info)) => {
                self.outputs.insert(output, info.name);
            }
            WaylandUpdate::Output(OutputUpdate::Remove(output)) => {
                self.outputs.remove(&output);
            }
        }
    }

    fn resolve_app(&mut self, info: &ToplevelInfo) {
        if info.app_id.is_empty() || self.apps.contains_key(&info.app_id) {
            return;
        }
        let context = DesktopLookupContext::new(info.app_id.as_str())
            .with_identifier(info.identifier.as_str())
            .with_title(info.title.as_str());
        let entry = desktop::resolve_desktop_entry(
            &mut self.desktop_cache,
            &context,
            &DesktopResolveOptions::default(),
        );
        let locales = self.desktop_cache.locales().to_vec();
        let name = entry
            .name(&locales)
            .map(|n| n.to_string())
            .unwrap_or_else(|| info.app_id.clone());
        let icon =
            fde::IconSource::from_unknown(entry.icon().unwrap_or(&info.app_id)).as_cosmic_icon();
        self.apps
            .insert(info.app_id.clone(), AppInfo { name, icon });
    }

    /// The window list: windows on a shown workspace first, then the rest, each group in the
    /// order the windows appeared.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = self
            .toplevels
            .iter()
            .map(|t| {
                let app = self.apps.get(&t.app_id);
                Row {
                    handle: t.foreign_toplevel.clone(),
                    title: t.title.clone(),
                    app_name: app
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| t.app_id.clone()),
                    icon: app.map(|a| a.icon.clone()).unwrap_or_else(|| {
                        icon::from_name("application-x-executable-symbolic").handle()
                    }),
                    active: t.state.contains(&State::Activated),
                    minimized: t.state.contains(&State::Minimized),
                    current: on_shown_workspace(&t.workspace, &self.active_workspaces),
                }
            })
            .collect();
        rows.sort_by_key(|r| !r.current);
        rows
    }

    /// Whether a fullscreen window is visible on the output named `output_name`: fullscreen,
    /// not minimized, on that output, and on a workspace shown right now. Focus doesn't matter.
    pub fn fullscreen_on(&self, output_name: &str) -> bool {
        let Some(output) = self
            .outputs
            .iter()
            .find(|(_, name)| name.as_deref() == Some(output_name))
            .map(|(output, _)| output)
        else {
            return false;
        };
        self.toplevels.iter().any(|t| {
            covers(
                t.state.contains(&State::Fullscreen),
                t.state.contains(&State::Minimized),
                t.output.contains(output),
                &t.workspace,
                &self.active_workspaces,
            )
        })
    }

    pub fn activate(&self, handle: ExtForeignToplevelHandleV1) {
        self.request(ToplevelRequest::Activate(handle));
    }

    pub fn close(&self, handle: ExtForeignToplevelHandleV1) {
        self.request(ToplevelRequest::Quit(handle));
    }

    fn request(&self, request: ToplevelRequest) {
        if let Some(tx) = &self.requests {
            let _ = tx.send(WaylandRequest::Toplevel(request));
        }
    }
}

/// A window without workspace info (older protocol) counts as shown.
fn on_shown_workspace<'a, W: PartialEq + 'a>(
    workspaces: impl IntoIterator<Item = &'a W>,
    active: &[W],
) -> bool {
    let mut any = false;
    for w in workspaces {
        any = true;
        if active.contains(w) {
            return true;
        }
    }
    !any
}

fn covers<'a, W: PartialEq + 'a>(
    fullscreen: bool,
    minimized: bool,
    on_output: bool,
    workspaces: impl IntoIterator<Item = &'a W>,
    active: &[W],
) -> bool {
    fullscreen && !minimized && on_output && on_shown_workspace(workspaces, active)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_on_shown_workspace_covers() {
        assert!(covers(true, false, true, &[1], &[1, 5]));
    }

    #[test]
    fn focus_is_irrelevant_but_the_rest_counts() {
        // Not fullscreen, minimized, other output, workspace switched away.
        assert!(!covers(false, false, true, &[1], &[1]));
        assert!(!covers(true, true, true, &[1], &[1]));
        assert!(!covers(true, false, false, &[1], &[1]));
        assert!(!covers(true, false, true, &[2], &[1, 5]));
    }

    #[test]
    fn no_workspace_info_counts_as_shown() {
        assert!(covers::<u32>(true, false, true, &[], &[1]));
        assert!(on_shown_workspace::<u32>(&[], &[]));
    }
}
