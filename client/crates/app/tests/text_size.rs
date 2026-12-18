//! The system's text size reaches every text of the theme (T8.3.7, PRD `UX1`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use client_app::text_size::{self, scale};
use client_core::i18n::Locale;
use client_testing::ui;
use client_ui::shell::Appearance;
use i_slint_core::lengths::LogicalLength;
use i_slint_core::properties::ChangeTracker;
use slint::ComponentHandle;

#[test]
fn the_scale_is_the_system_size_against_the_usual_one() {
    assert_eq!(scale(Some(17.0), Some(17.0)), 1.0);
    assert_eq!(scale(Some(21.0), Some(14.0)), 1.5);
    // Within what the design holds.
    assert_eq!(scale(Some(53.0), Some(17.0)), 2.0);
    assert_eq!(scale(Some(10.0), Some(17.0)), 0.85);
    // Nothing reported, or nothing to compare with (macOS).
    assert_eq!(scale(None, Some(17.0)), 1.0);
    assert_eq!(scale(Some(20.0), None), 1.0);
    assert_eq!(scale(Some(f32::NAN), Some(14.0)), 1.0);
    assert_eq!(scale(Some(0.0), Some(14.0)), 1.0);
}

fn system_size(size: f32) {
    i_slint_core::with_existing_context(|context| {
        context.set_platform_default_font_size(Some(LogicalLength::new(size)));
    })
    .unwrap();
    ChangeTracker::run_change_handlers();
}

#[test]
fn text_grows_with_the_system_and_when_it_changes() {
    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    system_size(14.0);
    text_size::follow(&window, Some(14.0));
    let appearance = window.global::<Appearance<'_>>();
    assert_eq!(appearance.get_text_scale(), 1.0);
    // A screen still to come.
    window
        .global::<client_ui::shell::Navigation<'_>>()
        .set_screen("notebooks".into());
    window.show().unwrap();
    let title = ui::element(&window, "Bu bölüm sonraki sürümlerde gelecek.");
    let usual = title.size().height;

    system_size(21.0);
    assert_eq!(appearance.get_text_scale(), 1.5);
    ui::advance(std::time::Duration::from_millis(50));
    let larger = title.size().height;
    assert!(
        (larger - usual * 1.5).abs() < 1.0,
        "the text went from {usual} to {larger}"
    );
}
