//! How `theme.slint` is written from the design's values (T8.3.1).
#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "../build_theme.rs"]
mod theme;

#[test]
fn every_kind_of_value_is_translated() {
    let css = r#"
:root {
  --font-body: "Figtree", sans-serif;
  --text-page: 32px;  --tracking-page: -0.02em; /* sayfa; başlığı */
  --ease-out: cubic-bezier(.2, .8, .2, 1);
  --dur-fast: 150ms;
  --ink: #1E1B17;
  --overlay: rgba(30, 27, 23, .42);
  --shadow-card: 0 1px 2px rgba(30, 27, 23, .04);
  --focus-ring: 0 0 0 2px #FFFFFF, 0 0 0 4px var(--ink);
}
:root[data-theme="aksam"] {
  --ink: #F4EFE7;
  --shadow-card: none;
}
"#;
    let theme = theme::theme(css);
    let lines: Vec<_> = theme.strip_prefix(theme::HEADER).unwrap().lines().collect();
    assert_eq!(
        lines,
        [
            "    out property <string> font-body: \"Figtree\";",
            "    out property <length> text-page: 32px * Appearance.text-scale;",
            "    out property <float> tracking-page: -0.02;",
            "    out property <easing> ease-out: cubic-bezier(0.2, 0.8, 0.2, 1);",
            "    out property <duration> dur-fast: 150ms;",
            "    out property <color> ink: Appearance.evening ? #F4EFE7 : #1E1B17;",
            "    out property <color> overlay: rgba(30, 27, 23, 0.42);",
            "    out property <Shadow> shadow-card: Appearance.evening \
             ? { x: 0px, y: 0px, blur: 0px, spread: 0px, color: transparent } \
             : { x: 0px, y: 1px, blur: 2px, spread: 0px, color: rgba(30, 27, 23, 0.04) };",
            "    out property <Shadow> focus-ring-1: \
             { x: 0px, y: 0px, blur: 0px, spread: 2px, color: #FFFFFF };",
            "    out property <Shadow> focus-ring-2: \
             { x: 0px, y: 0px, blur: 0px, spread: 4px, color: root.ink };",
            "}",
        ]
    );
}
