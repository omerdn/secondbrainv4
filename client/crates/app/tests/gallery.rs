//! The gallery shows every component, in every state, look and text size (T8.3.8). Only debug builds
//! have it.
#![cfg(debug_assertions)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use chrono::NaiveDate;
use client_app::gallery::{self, SCALES};
use client_testing::ui;
use client_ui::gallery::{Gallery, Touch};
use client_ui::shell::{Appearance, Look};
use slint::{ComponentHandle, LogicalSize};

/// What each page must have, by the label a screen reader reads.
const PAGES: [(&str, &[&str]); 6] = [
    (
        "Yazı",
        &[
            "İyi günler, Ömer",
            "Görevler",
            "Bitiş tarihi",
            "Henüz görev yok",
            "Vurgulu pano kartı",
        ],
    ),
    (
        "Düğmeler",
        &[
            "Kaydet",
            "Çöpe at",
            "Düzenle",
            "Sabitle",
            "Haftalık plan kartı",
            "ev",
            "Tekrarla",
            "Bildirimler",
        ],
    ),
    ("Alanlar", &["Ad", "Adsız", "Not"]),
    (
        "Seçiciler",
        &[
            "Bitiş",
            "Hatırlatma",
            "Saat dilimi",
            "Öncelik",
            "Sütun rengi",
            "Renk",
            "Arkadaşlar",
        ],
    ),
    (
        "Katmanlar",
        &[
            "Pencere",
            "Alt sayfa",
            "Onay",
            "Panel",
            "Çekmece",
            "Menü",
            "Takvim",
        ],
    ),
    (
        "Grafikler",
        &[
            "Son bir yıl",
            "İlerleme",
            "Plana göre",
            "Bugün",
            "Son 7 gün",
            "Son 30 gün",
        ],
    ),
];

fn settle() {
    ui::advance(Duration::from_millis(400));
}

fn open() -> Gallery {
    ui::start();
    let window = gallery::window(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap()).unwrap();
    // Tall enough that no page has to scroll: what is scrolled away cannot be found.
    window.window().set_size(LogicalSize::new(1100.0, 2000.0));
    window.show().unwrap();
    settle();
    window
}

fn go_to(window: &Gallery, page: &str) {
    ui::click(&ui::element(window, page));
    settle();
}

#[test]
fn every_page_shows_its_components() {
    let window = open();
    for (page, labels) in PAGES {
        go_to(&window, page);
        for label in labels {
            assert!(
                !ui::elements(&window, label).is_empty(),
                "“{label}” is missing on “{page}”"
            );
        }
    }
}

#[test]
fn the_switches_change_the_look_the_text_size_and_touch() {
    let window = open();
    let appearance = window.global::<Appearance<'_>>();

    ui::click(&ui::element(&window, "Akşam"));
    assert_eq!(appearance.get_look(), Look::Evening);
    assert!(appearance.get_evening());
    ui::click(&ui::element(&window, "Gündüz"));
    assert_eq!(appearance.get_look(), Look::Day);
    assert!(!appearance.get_evening());

    for (switch, scale) in ["%85", "%100", "%150", "%200"].into_iter().zip(SCALES) {
        ui::click(&ui::element(&window, switch));
        assert_eq!(appearance.get_text_scale(), scale);
    }
    assert_eq!(gallery::scale_at(4), None);

    let finger = window.global::<Touch<'_>>().get_finger();
    ui::click(&ui::element(&window, "Parmak"));
    assert_eq!(window.global::<Touch<'_>>().get_finger(), !finger);
}

#[test]
fn disabled_and_loading_reach_the_components() {
    let window = open();
    go_to(&window, "Düğmeler");
    let save = || ui::elements(&window, "Kaydet").into_iter().next().unwrap();
    assert_eq!(save().accessible_enabled(), Some(true));
    ui::click(&ui::element(&window, "Kapalı"));
    settle();
    assert_eq!(save().accessible_enabled(), Some(false));
    ui::click(&ui::element(&window, "Kapalı"));
    ui::click(&ui::element(&window, "Yükleniyor"));
    settle();
    assert!(window.get_loading());
}

#[test]
fn the_layers_open_from_their_page() {
    let window = open();
    go_to(&window, "Katmanlar");
    ui::click(&ui::element(&window, "Pencere"));
    settle();
    assert!(!ui::elements(&window, "Görev oluştur").is_empty());
}

#[test]
fn every_page_is_reached_with_the_keyboard_in_reading_order() {
    let window = open();
    for (page, _) in PAGES {
        go_to(&window, page);
        // From the page's tab on; read from the top of the window.
        let mut order = ui::tab_order(&window);
        let top = order.iter().position(|name| name == "Görünüm").unwrap();
        order.rotate_left(top);
        assert_eq!(
            ui::out_of_keyboard_reach(&window, &order),
            Vec::<String>::new(),
            "{page}"
        );
        assert_eq!(
            ui::against_reading_order(&window, &order),
            Vec::<String>::new(),
            "{page}"
        );
    }
}
