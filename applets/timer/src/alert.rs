// SPDX-License-Identifier: MPL-2.0

//! The notification for a finished timer: a click dismisses the timer; where the
//! notification server shows buttons, there is also +1 min.

/// What the user did with the notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Snooze,
    Dismiss,
    /// Closed or expired without a button.
    None,
}

pub struct Text {
    pub summary: String,
    pub body: String,
    pub snooze: String,
    pub dismiss: String,
}

/// Shows the notification and waits until it is answered or closed.
pub async fn show(text: Text) -> Action {
    let result = tokio::task::spawn_blocking(move || {
        notify_rust::Notification::new()
            .appname("Timer")
            .icon("alarm-symbolic")
            .summary(&text.summary)
            .body(&text.body)
            // "default" is what a click on the notification does (COSMIC shows no
            // buttons, only the click); servers that do show buttons list the others.
            .action("default", &text.dismiss)
            .action("snooze", &text.snooze)
            .show()
            .map(|handle| {
                let mut action = Action::None;
                handle.wait_for_action(|key| {
                    action = match key {
                        "snooze" => Action::Snooze,
                        "default" => Action::Dismiss,
                        _ => Action::None,
                    }
                });
                action
            })
    })
    .await;

    match result {
        Ok(Ok(action)) => action,
        Ok(Err(err)) => {
            tracing::warn!(%err, "failed to send notification");
            Action::None
        }
        Err(err) => {
            tracing::warn!(%err, "notification task panicked");
            Action::None
        }
    }
}
