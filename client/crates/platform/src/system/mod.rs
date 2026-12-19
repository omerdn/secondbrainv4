//! What the operating system says about the network and about sleep (T8.2.15, `BP5`).
//!
//! The system calls us; nothing is polled and no timer runs. Without these reports the app works
//! as well, only later: the connection then finds out by its next ping or by a failed request.
//!
//! | | Network | Awake, or in front again |
//! |---|---|---|
//! | macOS | `NWPathMonitor` | `NSWorkspaceDidWakeNotification` |
//! | iOS | `NWPathMonitor` | `UIApplicationWillEnterForegroundNotification` |
//! | Windows | default routes | suspend/resume notification |
//! | Android | `NetworkCallback` | `ActivityLifecycleCallbacks` |

use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};

use client_core::connection::Connection;

#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod apple;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "android")]
use android as source;
#[cfg(target_os = "android")]
pub(crate) use android::share_class as android_class;
#[cfg(any(target_os = "macos", target_os = "ios"))]
use apple as source;
#[cfg(target_os = "windows")]
use windows as source;

/// A report of the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemEvent {
    /// The network is another one, or there is none (`false`). The network is not the internet:
    /// `true` is a reason to look, not a promise.
    Network(bool),
    /// The computer woke up, or the app came to the front on a phone.
    Resumed,
}

type Listener = Arc<dyn Fn(SystemEvent) + Send + Sync>;

/// For the whole process, like the system's own reports. The callbacks need no pointer to them.
static LISTENERS: Mutex<Vec<Listener>> = Mutex::new(Vec::new());
static STARTED: Once = Once::new();
static NETWORK: Mutex<Network> = Mutex::new(Network::new());

/// Tells the connection from now on until the app ends. Call it once, on the main thread.
pub fn follow(connection: &Connection) {
    let connection = connection.clone();
    listen(move |event| match event {
        SystemEvent::Network(available) => connection.network_changed(available),
        SystemEvent::Resumed => connection.resumed(),
    });
}

/// Calls `listener` from now on until the app ends, on any thread. Call it on the main thread.
pub fn listen(listener: impl Fn(SystemEvent) + Send + Sync + 'static) {
    let listener: Listener = Arc::new(listener);
    lock(&LISTENERS).push(Arc::clone(&listener));
    // A later listener has missed that there is no network.
    if lock(&NETWORK).0 == Some(false) {
        listener(SystemEvent::Network(false));
    }
    STARTED.call_once(|| {
        if let Err(error) = source::start() {
            // The app works without them.
            tracing::warn!(%error, "some reports of the system are missing");
        }
    });
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn report(event: SystemEvent) {
    tracing::info!(?event, "the system reports");
    // Not called under the lock: a listener may do anything.
    let listeners = lock(&LISTENERS).clone();
    for listener in listeners {
        listener(event);
    }
}

/// The system's view of the network now; `report`s it if it says something new.
fn network(available: bool) {
    let event = lock(&NETWORK).now(available);
    if let Some(event) = event {
        report(event);
    }
}

fn resumed() {
    report(SystemEvent::Resumed);
}

/// What was said last.
struct Network(Option<bool>);

impl Network {
    const fn new() -> Self {
        Self(None)
    }

    fn now(&mut self, available: bool) -> Option<SystemEvent> {
        let before = self.0.replace(available);
        match (before, available) {
            // As expected at the start, or still nothing.
            (None, true) | (Some(false), false) => None,
            // "Still there" means another network: the old connection may be dead.
            _ => Some(SystemEvent::Network(available)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_news_about_the_network_is_passed_on() {
        let said = |reports: &[bool]| -> Vec<bool> {
            let mut network = Network::new();
            let news = reports.iter().filter_map(|it| network.now(*it));
            news.map(|it| it == SystemEvent::Network(true)).collect()
        };
        assert!(said(&[true]).is_empty());
        assert_eq!(said(&[false, false]), [false]);
        assert_eq!(said(&[true, false, false, true]), [false, true]);
        // From one network to another.
        assert_eq!(said(&[true, true]), [true]);
    }
}
