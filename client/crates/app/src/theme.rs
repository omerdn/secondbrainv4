//! Shows the theme chosen on this device (PRD `UX8`, T8.3.1). The rule is `client_core::theme`, the
//! colors are `Theme` in `client-ui`.

use std::rc::Rc;
use std::sync::Arc;

use chrono::Local;
use client_core::clock::Clock;
use client_core::preferences::DevicePreferences;
use client_core::theme::Look;
use client_platform::system::{self, SystemEvent};
use client_ui::shell::{self, AppWindow, Appearance};
use slint::{ComponentHandle, Timer, TimerMode, Weak};

/// Keeps the look of a window right for as long as it is held.
#[derive(Clone)]
pub struct ThemeSwitch(Rc<Inner>);

struct Inner {
    window: Weak<AppWindow>,
    preferences: DevicePreferences,
    clock: Arc<dyn Clock>,
    /// Runs only with "Otomatik", and once for each change.
    next: Timer,
}

impl ThemeSwitch {
    /// Sets the look, and from now on changes it by the hour if that is chosen.
    pub fn new(window: &AppWindow, preferences: DevicePreferences, clock: Arc<dyn Clock>) -> Self {
        let switch = Self(Rc::new(Inner {
            window: window.as_weak(),
            preferences,
            clock,
            next: Timer::default(),
        }));
        switch.refresh();
        switch
    }

    /// Looks at the choice and the clock again.
    pub fn refresh(&self) {
        let Some(window) = self.0.window.upgrade() else {
            self.0.next.stop();
            return;
        };
        let now = self.0.clock.now().with_timezone(&Local);
        let (look, wait) = self.0.preferences.current().theme.look(&now);
        window.global::<Appearance<'_>>().set_look(match look {
            Look::System => shell::Look::System,
            Look::Day => shell::Look::Day,
            Look::Evening => shell::Look::Evening,
        });
        crate::system_bars::update(&window);
        let Some(wait) = wait else {
            self.0.next.stop();
            return;
        };
        let switch = Rc::downgrade(&self.0);
        self.0.next.start(TimerMode::SingleShot, wait, move || {
            if let Some(switch) = switch.upgrade() {
                Self(switch).refresh();
            }
        });
    }

    /// Follows the choice in the settings. Timers stand still while the device sleeps, so the hour
    /// is also checked when it wakes up. Needs an event loop.
    pub fn follow(&self) -> Result<(), slint::PlatformError> {
        let mut choices = self.0.preferences.subscribe();
        let (woken, mut wakes) = tokio::sync::mpsc::unbounded_channel();
        system::listen(move |event| {
            if event == SystemEvent::Resumed {
                let _ = woken.send(());
            }
        });
        let switch = self.clone();
        slint::spawn_local(async move {
            loop {
                tokio::select! {
                    changed = choices.changed() => if changed.is_err() { return },
                    Some(()) = wakes.recv() => {}
                }
                switch.refresh();
            }
        })
        .map_err(|error| slint::PlatformError::Other(error.to_string()))?;
        Ok(())
    }
}
