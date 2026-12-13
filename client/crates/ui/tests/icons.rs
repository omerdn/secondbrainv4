//! The drawings of the icon dictionary (T8.3.2, `UX1`). A mistake in a path is not an error in Slint:
//! the icon is only missing or cut off.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeSet;

use kurbo::{BezPath, Cap, Join, Rect, Shape, Stroke, StrokeOpts, stroke};

/// Meaning, kind of drawing, SVG path.
fn drawings() -> Vec<(&'static str, &'static str, &'static str)> {
    let source = include_str!("../slint/icons.slint");
    let mut found = Vec::new();
    for line in source.lines() {
        let Some(rest) = line.trim().strip_prefix("out property <IconShape> ") else {
            continue;
        };
        let (meaning, shape) = rest.split_once(": {").expect("a value");
        for kind in ["line", "dots"] {
            if let Some((_, path)) = shape.split_once(&format!("{kind}: \"")) {
                found.push((meaning, kind, path.split_once('"').expect("ends").0));
            }
        }
    }
    found
}

#[test]
fn every_icon_is_a_drawing_inside_its_grid() {
    let drawings = drawings();
    let meanings: BTreeSet<_> = drawings.iter().map(|it| it.0).collect();
    assert!(meanings.len() > 100, "{} found", meanings.len());
    let grid = Rect::new(0.0, 0.0, 24.0, 24.0);
    for (meaning, kind, path) in drawings {
        let path =
            BezPath::from_svg(path).unwrap_or_else(|error| panic!("{meaning}, {kind}: {error}"));
        let ink = if kind == "line" {
            let pen = Stroke::new(1.8)
                .with_caps(Cap::Round)
                .with_join(Join::Round);
            stroke(path, &pen, &StrokeOpts::default(), 0.01).bounding_box()
        } else {
            path.bounding_box()
        };
        assert!(
            ink.width() > 1.0 && ink.height() > 1.0,
            "{meaning}: nothing"
        );
        assert!(
            grid.inflate(0.01, 0.01).union(ink) == grid.inflate(0.01, 0.01),
            "{meaning}, {kind}: {ink:?}"
        );
    }
}
