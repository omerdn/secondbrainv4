//! The Çalışma oturumu screen (T8.5.9), started with every user who signs in.

use std::sync::Arc;

use client_core::clock::Clock;
use client_core::connection::Notice;
use client_core::state::Topic;
use client_ui::shell::AppWindow;
use client_ui::toasts::Toasts;
use feature_sessions::{SessionPanel, Surroundings};

use crate::account::Signing;

/// The event the server sends when a session's timer changed (ARCHITECTURE §11).
const TIMER_EVENT: &str = "session.timer";

/// Connects the screen. Its timer changed elsewhere (another device) is read again when the
/// server says so; the event's own timer is not used, the read gives the log as well.
pub fn start(
    window: &AppWindow,
    signing: &Signing,
    runtime: &tokio::runtime::Handle,
    toasts: Toasts,
    clock: Arc<dyn Clock>,
) -> SessionPanel<AppWindow> {
    let panel = SessionPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            toasts,
            clock,
        },
    );
    let following = panel.clone();
    signing.when_entered(move |user| following.follow(user.id.into()));
    let mut notices = signing.connection.notices();
    // The notices come from the runtime; they are handled on the interface thread.
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    runtime.spawn(async move {
        while let Some(notice) = notices.next().await {
            let timer = matches!(&notice, Notice::Event(event) if event.name == TIMER_EVENT);
            if timer && sender.send(()).is_err() {
                return;
            }
        }
    });
    let store = signing.store.clone();
    let listened = slint::spawn_local(async move {
        while receiver.recv().await.is_some() {
            store.invalidate(&[Topic::Sessions]);
        }
    });
    if let Err(error) = listened {
        tracing::error!(%error, "session events cannot be followed");
    }
    panel
}
