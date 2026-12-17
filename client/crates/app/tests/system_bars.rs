//! The bars the system draws follow the chosen look (T8.3.9, PRD `UX8`).

use client_app::system_bars::dark;
use client_ui::shell::Look;

#[test]
fn ux8_a_chosen_look_is_forced_and_the_system_look_is_left_to_the_system() {
    assert_eq!(dark(Look::Day), Some(false));
    assert_eq!(dark(Look::Evening), Some(true));
    // Back to the system: its look now, not the one it had before a look was chosen.
    assert_eq!(dark(Look::System), None);
}
