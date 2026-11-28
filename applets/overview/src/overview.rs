// SPDX-License-Identifier: GPL-3.0-only

//! Opening and closing the workspaces overview and the App Library.
//!
//! The overview through `cosmic-workspaces`' D-Bus interface (`Show`, `Hide`, and the `Shown` /
//! `Hidden` signals, as on COSMIC 1.11), so a toggle never starts a second process. The proxy
//! follows lethevimlet's hot corner applet (`83ec86c`, GPL-3.0-only), with `Hide` and the
//! signals added. The App Library the way the stock panel button starts its target.

use cosmic::iced::{Subscription, stream};
use futures::{SinkExt, StreamExt};
use std::process::Command;

pub const WORKSPACES_ID: &str = "com.system76.CosmicWorkspaces";

#[zbus::proxy(
    interface = "com.system76.CosmicWorkspaces",
    default_service = "com.system76.CosmicWorkspaces",
    default_path = "/com/system76/CosmicWorkspaces"
)]
trait Workspaces {
    /// Displays the workspaces view.
    fn show(&self) -> zbus::Result<()>;
    /// Hides the workspaces view.
    fn hide(&self) -> zbus::Result<()>;
    #[zbus(signal)]
    fn shown(&self) -> zbus::Result<()>;
    #[zbus(signal)]
    fn hidden(&self) -> zbus::Result<()>;
}

async fn proxy() -> zbus::Result<WorkspacesProxy<'static>> {
    let connection = zbus::Connection::session().await?;
    WorkspacesProxy::new(&connection).await
}

/// Shows the overview if `shown` is false, hides it otherwise. Falls back to starting
/// `cosmic-workspaces`, as the stock button does, if D-Bus fails.
pub async fn toggle(shown: bool) {
    let result = match proxy().await {
        Ok(proxy) if shown => proxy.hide().await,
        Ok(proxy) => proxy.show().await,
        Err(err) => Err(err),
    };
    if let Err(err) = result {
        tracing::warn!(%err, "workspaces D-Bus call failed, starting cosmic-workspaces");
        spawn("cosmic-workspaces");
    }
}

/// Starts `exec` through the shell and reaps it, as the stock button's `Msg::Press` does.
pub fn spawn(exec: &str) {
    if let Ok(mut child) = Command::new("sh")
        .arg("-c")
        .arg(format!("exec {exec}"))
        .spawn()
    {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

/// `true` when the overview opens, `false` when it closes.
pub fn subscription() -> Subscription<bool> {
    struct Signals;
    Subscription::run_with(std::any::TypeId::of::<Signals>(), |_| {
        stream::channel(
            4,
            |mut output: futures::channel::mpsc::Sender<bool>| async move {
                loop {
                    if let Err(err) = listen(&mut output).await {
                        tracing::warn!(%err, "workspaces signals unavailable");
                    }
                    // The service may come back (e.g. after a COSMIC update); try again later.
                    tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                }
            },
        )
    })
}

async fn listen(output: &mut futures::channel::mpsc::Sender<bool>) -> zbus::Result<()> {
    let proxy = proxy().await?;
    let shown = proxy.receive_shown().await?.map(|_| true);
    let hidden = proxy.receive_hidden().await?.map(|_| false);
    let mut both = futures::stream::select(shown, hidden);
    while let Some(state) = both.next().await {
        if output.send(state).await.is_err() {
            break;
        }
    }
    Ok(())
}
