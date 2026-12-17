//! Gives the parts the system draws the chosen look (PRD `UX8`, T8.3.9): the title bar on macOS and
//! Windows, the status bar on iOS. Android needs nothing here: Slint colors its bars' icons by the
//! window's background, which is `Theme.bg`.

use client_ui::shell::{Appearance, Look};
use slint::ComponentHandle;

/// Whether the bars are dark; `None` leaves them to the system, also when it changes later.
pub fn dark(look: Look) -> Option<bool> {
    match look {
        Look::Day => Some(false),
        Look::Evening => Some(true),
        _ => None,
    }
}

/// Gives the bars the window's current look, now or as soon as the system has made the window.
/// Without an event loop, or without winit (tests), nothing happens.
pub(crate) fn update<W>(window: &W)
where
    W: ComponentHandle + 'static,
    for<'a> Appearance<'a>: slint::Global<'a, W>,
{
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "ios"))]
    {
        use slint::winit_030::WinitWindowAccessor;

        let weak = window.as_weak();
        let _ = slint::spawn_local(async move {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let Ok(native) = window.window().winit_window().await else {
                return;
            };
            // What is chosen when the window is there, not when it was asked for.
            set(&native, dark(window.global::<Appearance<'_>>().get_look()));
        });
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "ios")))]
    let _ = window;
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn set(window: &slint::winit_030::winit::window::Window, dark: Option<bool>) {
    use slint::winit_030::winit::window::Theme;
    window.set_theme(dark.map(|dark| if dark { Theme::Dark } else { Theme::Light }));
}

#[cfg(target_os = "ios")]
fn set(window: &slint::winit_030::winit::window::Window, dark: Option<bool>) {
    use slint::winit_030::winit::platform::ios::{StatusBarStyle, WindowExtIOS};
    window.set_preferred_status_bar_style(match dark {
        Some(true) => StatusBarStyle::LightContent,
        Some(false) => StatusBarStyle::DarkContent,
        None => StatusBarStyle::Default,
    });
}
