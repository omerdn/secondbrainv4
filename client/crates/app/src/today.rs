//! The Bugün screen (T8.5.11), started with every user who signs in.

use std::rc::Rc;
use std::sync::Arc;

use client_core::clock::Clock;
use client_core::route::Screen;
use client_core::search::screen_of;
use client_core::tags::TagFilter;
use client_platform::share::{self, ShareError, Shared};
use client_platform::system::{self, SystemEvent};
use client_ui::shell::AppWindow;
use client_ui::toasts::Toasts;
use feature_today::{
    Open, Outcome, Place, Share, Surroundings, TodayPanel, WrappedPanel, WrappedSurroundings,
};
use slint::ComponentHandle;

use crate::account::Signing;
use crate::navigation::Navigator;
use crate::routines::Routines;
use crate::tasks::Tasks;

/// Connects the screen. A row opens its item over the item's own screen, as search does; quick
/// add opens "Yeni görev" here, and +1 asks for the trackers' amounts with the Rutinler screen's
/// window.
#[allow(clippy::too_many_arguments)]
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    routines: &Routines,
    tasks: &Tasks,
    filter: TagFilter,
    toasts: Toasts,
    clock: Arc<dyn Clock>,
) -> TodayPanel<AppWindow> {
    let open: Open = {
        let navigator = navigator.clone();
        Rc::new(move |item, kind| match screen_of(kind) {
            Some(screen) => {
                navigator.open(screen);
                navigator.show_detail(item);
            }
            None => tracing::warn!(area = "today", "a row has no screen yet"),
        })
    };
    let go = {
        let navigator = navigator.clone();
        let create = tasks.create.clone();
        let window = window.as_weak();
        Rc::new(move |place: Place| match place {
            Place::Routines => navigator.open(Screen::Routines),
            Place::Session => navigator.open(Screen::Session),
            Place::NewTask(title) => create.start_with(&title),
            Place::NewGoal => {
                if let Some(window) = window.upgrade() {
                    window
                        .global::<client_ui::goals::NewGoal<'_>>()
                        .set_open(true);
                }
            }
        })
    };
    let panel = TodayPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            filter,
            toasts,
            clock,
            open,
            go,
            ask: routines.amounts.asker(false),
        },
    );
    let following = panel.clone();
    signing.when_entered(move |user| following.follow(&user.username));
    panel
}

/// The Wrapped cards under the day (`OZ2`, `OZ5`), read again with every user who signs in.
pub fn start_wrapped(
    window: &AppWindow,
    signing: &Signing,
    share: Share,
) -> WrappedPanel<AppWindow> {
    let panel = WrappedPanel::attach(
        window,
        WrappedSurroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            share,
            saves: cfg!(any(target_os = "macos", target_os = "windows")),
        },
    );
    let following = panel.clone();
    signing.when_entered(move |_| following.follow());
    panel
}

/// Draws the image away from the window's thread, then saves it on the desktop or opens the
/// phone's share screen there (`OZ6`: it never leaves the device otherwise).
pub fn device_share(runtime: tokio::runtime::Handle) -> Share {
    Rc::new(move |svg, name, answer| {
        let drawing = runtime.spawn_blocking(move || share::png(&svg));
        let started = slint::spawn_local(async move {
            let outcome = match drawing.await.ok().flatten() {
                None => Outcome::Failed,
                Some(png) => match share::share_png(&png, &name) {
                    Ok(Shared::Saved(path)) => Outcome::Saved(
                        path.file_name()
                            .map(|file| file.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                    ),
                    Ok(Shared::Opened) => Outcome::Opened,
                    Err(ShareError::Unsupported) => Outcome::Unsupported,
                    Err(ShareError::Failed) => Outcome::Failed,
                },
            };
            answer(outcome);
        });
        if let Err(error) = started {
            tracing::error!(%error, "the image cannot be made");
        }
    })
}

/// Timers stand still while the device sleeps, so the date is looked at again when it wakes up.
/// Needs an event loop.
pub fn follow_wakes(panel: &TodayPanel<AppWindow>) -> Result<(), slint::PlatformError> {
    let (woken, mut wakes) = tokio::sync::mpsc::unbounded_channel();
    system::listen(move |event| {
        if event == SystemEvent::Resumed {
            let _ = woken.send(());
        }
    });
    let panel = panel.clone();
    slint::spawn_local(async move {
        while wakes.recv().await.is_some() {
            panel.check_day();
        }
    })
    .map(drop)
    .map_err(|error| slint::PlatformError::Other(error.to_string()))
}
