//! Tells Slint about the system's wish for less motion (PRD `UX7`, ADR-0036). Every `animate` in the
//! interface then jumps to its end.

use client_platform::motion;
use i_slint_core::MotionPreference;

/// Follows the setting from now on. Call it once, when there is a window.
pub(crate) fn follow() {
    tell();
    motion::on_change(|| {
        // Fails only when the app is ending.
        let _ = slint::invoke_from_event_loop(tell);
    });
}

fn tell() {
    let preference = if motion::is_reduced() {
        MotionPreference::Reduced
    } else {
        MotionPreference::NoPreference
    };
    let _ = i_slint_core::with_existing_context(|context| {
        context.set_motion_preference(preference);
    });
}
