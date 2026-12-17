//! Writes `theme.slint` from `design/tokens/tokens.css`, the one source of the design's values
//! (T8.3.1, `UX14`). Names and values stay the same; only the notation changes.
//!
//! A value this translation does not understand stops the build; nothing is left out silently.

use std::fmt::Write as _;

pub(crate) const HEADER: &str = r#"// Written from `design/tokens/tokens.css` by `build_theme.rs`.
//
// Names and values are the design's. A shadow with two layers has a `-1` and a `-2`; `-1` is on top.
// `tracking-*` is a factor of the font size: `letter-spacing: self.font-size * Theme.tracking-label`.
// Text sizes and line heights follow the system's text size (`Appearance.text-scale`); controls grow
// with them but never shrink below the design's height.

import { Appearance } from "appearance.slint";

// For `drop-shadow-*`; the blur is CSS's.
export struct Shadow {
    x: length,
    y: length,
    blur: length,
    spread: length,
    color: color,
}

export global Theme {
"#;

type Variables<'a> = Vec<(&'a str, &'a str)>;

/// The variables of the first rule that starts with `selector`, in their order.
fn variables<'a>(css: &'a str, selector: &str) -> Variables<'a> {
    let (_, rest) = css
        .split_once(&format!("{selector} {{"))
        .expect("the rule exists");
    let (mut rest, _) = rest.split_once("\n}").expect("the rule ends");
    let mut found = Vec::new();
    while let Some((before, after)) = rest.split_once("--") {
        assert!(
            without_comments(before).is_empty(),
            "not a variable: {before}"
        );
        let (variable, after) = after.split_once(';').expect("a variable ends with `;`");
        let (name, value) = variable.split_once(':').expect("a variable has a value");
        found.push((name.trim(), value.trim()));
        rest = after;
    }
    assert!(without_comments(rest).is_empty(), "not a variable: {rest}");
    found
}

fn without_comments(css: &str) -> String {
    let mut parts = css.split("/*");
    let mut kept = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        kept.push_str(part.split_once("*/").expect("the comment ends").1);
    }
    kept.trim().to_owned()
}

/// Splits at `separator`, but not inside parentheses.
fn split(text: &str, separator: char) -> Vec<&str> {
    let mut depth = 0;
    text.split(|it| {
        match it {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        it == separator && depth == 0
    })
    .map(str::trim)
    .filter(|part| !part.is_empty())
    .collect()
}

fn number(text: &str) -> Option<f64> {
    text.parse().ok()
}

fn length(text: &str) -> Option<String> {
    if text == "0" {
        return Some("0px".to_owned());
    }
    let value = number(text.strip_suffix("px")?)?;
    Some(format!("{value}px"))
}

fn arguments<'a>(text: &'a str, function: &str) -> Option<Vec<&'a str>> {
    let inside = text
        .strip_prefix(function)?
        .strip_prefix('(')?
        .strip_suffix(')')?;
    Some(split(inside, ','))
}

fn color(text: &str) -> Option<String> {
    if let Some(digits) = text.strip_prefix('#') {
        let valid = digits.len() == 6 && digits.bytes().all(|it| it.is_ascii_hexdigit());
        return valid.then(|| text.to_owned());
    }
    if let Some(name) = arguments(text, "var") {
        return Some(format!("root.{}", name.first()?.strip_prefix("--")?));
    }
    let numbers: Vec<f64> = arguments(text, "rgba")?
        .into_iter()
        .map(number)
        .collect::<Option<_>>()?;
    let [red, green, blue, alpha] = numbers[..] else {
        return None;
    };
    Some(format!("rgba({red}, {green}, {blue}, {alpha})"))
}

fn shadow(text: &str) -> Option<String> {
    let parts = split(text, ' ');
    let (shade, lengths) = parts.split_last()?;
    let mut lengths: Vec<String> = lengths.iter().map(|it| length(it)).collect::<Option<_>>()?;
    if lengths.len() == 3 {
        lengths.push("0px".to_owned());
    }
    let [x, y, blur, spread] = &lengths[..] else {
        return None;
    };
    let shade = color(shade)?;
    Some(format!(
        "{{ x: {x}, y: {y}, blur: {blur}, spread: {spread}, color: {shade} }}"
    ))
}

/// Type and value in Slint, one for each layer.
fn translate(name: &str, value: &str) -> Vec<(&'static str, String)> {
    if name.starts_with("shadow-") || name.contains("focus-ring") {
        if value == "none" {
            let nothing =
                "{ x: 0px, y: 0px, blur: 0px, spread: 0px, color: transparent }".to_owned();
            return vec![("Shadow", nothing)];
        }
        let layers = split(value, ',').into_iter();
        return layers
            .map(|layer| {
                let layer = shadow(layer).unwrap_or_else(|| panic!("--{name}: {layer}"));
                ("Shadow", layer)
            })
            .collect();
    }
    if name.starts_with("font-") {
        // The first family is in the program, so the ones after it are never needed.
        let family = split(value, ',').into_iter().next();
        let family = family.filter(|it| it.len() > 2 && it.starts_with('"') && it.ends_with('"'));
        let family = family.unwrap_or_else(|| panic!("--{name}: no family"));
        return vec![("string", family.to_owned())];
    }
    let translated = if let Some(value) = color(value) {
        Some(("color", value))
    } else if let Some(value) = length(value) {
        Some(("length", value))
    } else if let Some(value) = value.strip_suffix("ms").and_then(number) {
        Some(("duration", format!("{value}ms")))
    } else if let Some(value) = value.strip_suffix("em").and_then(number) {
        Some(("float", format!("{value}")))
    } else {
        let curve = arguments(value, "cubic-bezier")
            .and_then(|it| it.into_iter().map(number).collect::<Option<Vec<_>>>());
        curve.filter(|it| it.len() == 4).map(|it| {
            let value = format!("cubic-bezier({}, {}, {}, {})", it[0], it[1], it[2], it[3]);
            ("easing", value)
        })
    };
    vec![translated.unwrap_or_else(|| panic!("--{name}: {value} is not understood"))]
}

/// Sizes that follow the system's text size (T8.3.7).
fn scaled(name: &str, kind: &str, value: String) -> String {
    if kind != "length" {
        return value;
    }
    if name.starts_with("text-") || name.starts_with("leading-") {
        format!("{value} * Appearance.text-scale")
    } else if name.starts_with("control-h") {
        format!("{value} * max(1, Appearance.text-scale)")
    } else {
        value
    }
}

/// `theme.slint` for the design's `tokens.css`.
pub(crate) fn theme(css: &str) -> String {
    let day = variables(css, ":root");
    let evening = variables(css, ":root[data-theme=\"aksam\"]");
    for (name, _) in &evening {
        assert!(day.iter().any(|it| it.0 == *name), "--{name}: only Akşam");
    }
    let mut slint = HEADER.to_owned();
    for (name, value) in day {
        let in_day = translate(name, value);
        let other = evening.iter().find(|it| it.0 == name);
        let in_evening = other.map_or_else(|| in_day.clone(), |it| translate(name, it.1));
        assert_eq!(in_day.len(), in_evening.len(), "--{name}: layers");
        let layers = in_day.len();
        for (layer, ((kind, day), (_, evening))) in in_day.into_iter().zip(in_evening).enumerate() {
            let name = if layers == 1 {
                name.to_owned()
            } else {
                format!("{name}-{}", layer + 1)
            };
            let value = if day == evening {
                day
            } else {
                format!("Appearance.evening ? {evening} : {day}")
            };
            let value = scaled(&name, kind, value);
            writeln!(slint, "    out property <{kind}> {name}: {value};").unwrap();
        }
    }
    slint.push_str("}\n");
    slint
}
