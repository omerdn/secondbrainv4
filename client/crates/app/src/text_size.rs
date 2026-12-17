//! The system's text size (PRD `UX1`, T8.3.7). Slint reads it on iOS (Dynamic Type), Android (font
//! size) and Windows (the size of message text); macOS has no such setting. Every text and line height
//! of the theme is multiplied by `Appearance.text-scale`.

use std::cell::RefCell;

use client_ui::shell::{AppWindow, Appearance};
use i_slint_core::properties::ChangeTracker;
use slint::ComponentHandle;

/// The body text size the system reports when nothing was changed, in logical pixels.
pub const USUAL: Option<f32> = if cfg!(target_os = "ios") {
    Some(17.0)
} else if cfg!(target_os = "android") {
    Some(14.0)
} else if cfg!(target_os = "windows") {
    // Segoe UI 9 pt.
    Some(12.0)
} else {
    None
};

/// Smaller than this, text is hard to read; larger, the design's fixed parts no longer hold it.
const SMALLEST: f32 = 0.85;
const LARGEST: f32 = 2.0;

/// How much larger than usual the system wants text, within what the design holds.
pub fn scale(reported: Option<f32>, usual: Option<f32>) -> f32 {
    match (reported, usual) {
        (Some(reported), Some(usual)) if reported.is_finite() && reported > 0.0 && usual > 0.0 => {
            (reported / usual).clamp(SMALLEST, LARGEST)
        }
        _ => 1.0,
    }
}

thread_local! {
    // Kept for as long as the thread runs, like the window.
    static TRACKERS: RefCell<Vec<ChangeTracker>> = const { RefCell::new(Vec::new()) };
}

/// Sets `Appearance.text-scale` now and whenever the system's text size changes. `usual` is
/// [`USUAL`] except in tests.
pub fn follow(window: &AppWindow, usual: Option<f32>) {
    let reported = || {
        let size =
            i_slint_core::with_existing_context(|context| context.platform_default_font_size());
        size.ok().flatten().map(|size| size.get())
    };
    let set = move |window: &AppWindow, scale: f32| {
        window.global::<Appearance<'_>>().set_text_scale(scale);
    };
    set(window, scale(reported(), usual));
    let tracker = ChangeTracker::default();
    tracker.init(
        window.as_weak(),
        move |_| scale(reported(), usual).to_bits(),
        move |window, bits| {
            if let Some(window) = window.upgrade() {
                set(&window, f32::from_bits(*bits));
            }
        },
    );
    TRACKERS.with_borrow_mut(|trackers| trackers.push(tracker));
}
