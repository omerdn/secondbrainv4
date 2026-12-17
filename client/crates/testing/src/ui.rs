//! Windows without a screen: finding and using elements, and comparing screenshots.
//!
//! Every test calls [`start`] first. There is no event loop and time stands still until [`advance`],
//! so tests neither wait nor race, and each `#[test]` has its own application.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use i_slint_backend_testing::{TestingBackend, TestingBackendOptions, mock_elapsed_time};
use i_slint_core::MotionPreference;
use i_slint_core::accessibility::AccessibleStringProperty;
use i_slint_core::item_tree::ParentItemTraversalMode;
use i_slint_core::items::{AccessibleRole as Role, ColorScheme};
use i_slint_core::window::WindowInner;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{
    ComponentHandle, LogicalPosition, LogicalSize, Rgba8Pixel, SharedPixelBuffer, SharedString,
};

pub use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};

/// The two looks of the interface (PRD `UX8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Gündüz
    Day,
    /// Akşam
    Evening,
}

/// The two shapes every screen is checked in, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A desktop window.
    Wide,
    /// A phone.
    Narrow,
}

impl Shape {
    fn size(self) -> LogicalSize {
        match self {
            Self::Wide => LogicalSize::new(1100.0, 720.0),
            Self::Narrow => LogicalSize::new(390.0, 844.0),
        }
    }
}

/// Prepares the thread of this test. Drawing is done by Skia, as in the application (ADR-0033), but
/// in memory.
pub fn start() {
    slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        threading: false,
        renderer_name: Some(SharedString::from("skia")),
    })))
    .expect("`start` is called once per test, before the first window");
    set_look(Look::Day);
}

/// Changes the look, as the system would.
pub fn set_look(look: Look) {
    let scheme = match look {
        Look::Day => ColorScheme::Light,
        Look::Evening => ColorScheme::Dark,
    };
    i_slint_core::with_existing_context(|context| context.set_color_scheme(scheme))
        .expect("`start` was called");
}

/// What the system says about motion. Give it back at the end; tests may share a thread.
pub fn set_less_motion(less: bool) {
    let preference = if less {
        MotionPreference::Reduced
    } else {
        MotionPreference::NoPreference
    };
    i_slint_core::with_existing_context(|context| context.set_motion_preference(preference))
        .expect("`start` was called");
}

/// Gives the window one of the two shapes.
pub fn set_shape(window: &impl ComponentHandle, shape: Shape) {
    window.window().set_size(shape.size());
}

/// Lets time pass for animations and timers.
pub fn advance(time: Duration) {
    mock_elapsed_time(time);
}

/// The one element a screen reader announces as `label`.
pub fn element(window: &impl ComponentHandle, label: &str) -> ElementHandle {
    let found = elements(window, label);
    assert_eq!(found.len(), 1, "elements called {label:?}");
    found.into_iter().next().unwrap()
}

/// Everything a screen reader announces as `label`. What has no role is not announced.
pub fn elements(window: &impl ComponentHandle, label: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(window, label)
        .filter(|element| {
            let role = element.accessible_role();
            role.is_some_and(|role| role != AccessibleRole::None)
        })
        .collect()
}

/// Presses and releases in the middle of the element, with the mouse or a finger.
pub fn click(element: &ElementHandle) {
    element.mock_single_click(PointerEventButton::Left);
}

fn middle(element: &ElementHandle) -> LogicalPosition {
    let (corner, size) = (element.absolute_position(), element.size());
    LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0)
}

/// Puts the pointer over the middle of the element.
pub fn hover(window: &impl ComponentHandle, element: &ElementHandle) {
    let position = middle(element);
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
}

/// Presses at a point of the window, without letting go.
pub fn hold(window: &impl ComponentHandle, position: LogicalPosition) {
    let button = PointerEventButton::Left;
    let window = window.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
}

/// Lets go at a point of the window and takes the pointer away.
pub fn release(window: &impl ComponentHandle, position: LogicalPosition) {
    let button = PointerEventButton::Left;
    let window = window.window();
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    window.dispatch_event(WindowEvent::PointerExited);
}

/// Types into whatever has the focus.
pub fn type_text(window: &impl ComponentHandle, text: &str) {
    for character in text.chars() {
        press(window, character);
    }
}

/// Presses one key: a character or a key such as `slint::platform::Key::Return`.
pub fn press(window: &impl ComponentHandle, key: impl Into<SharedString>) {
    let text = key.into();
    let window = window.window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

/// What the keyboard is on, as a screen reader names it: the focused element or the nearest one around
/// it with a name. `None` when nothing has the focus.
pub fn focused(window: &impl ComponentHandle) -> Option<String> {
    let inner = WindowInner::from_pub(window.window());
    let mut item = inner.focus_item.borrow().upgrade()?;
    loop {
        if item.accessible_role() != Role::None {
            let label = item.accessible_string_property(AccessibleStringProperty::Label);
            if let Some(label) = label.filter(|label| !label.is_empty()) {
                return Some(label.into());
            }
        }
        item = item.parent_item(ParentItemTraversalMode::FindAllParents)?;
    }
}

/// The names the Tab key goes through from where the focus is, once around the window.
pub fn tab_order(window: &impl ComponentHandle) -> Vec<String> {
    walk(window, Key::Tab)
}

/// The same backwards, with Shift+Tab.
pub fn back_tab_order(window: &impl ComponentHandle) -> Vec<String> {
    walk(window, Key::Backtab)
}

fn walk(window: &impl ComponentHandle, key: Key) -> Vec<String> {
    let mut order: Vec<String> = Vec::new();
    for _ in 0..300 {
        press(window, key);
        let Some(now) = focused(window) else { break };
        if order.first() == Some(&now) {
            return order;
        }
        order.push(now);
    }
    panic!("{key:?} does not come back to where it started: {order:?}");
}

/// What can be used and is not on the way of the Tab key. A list, a tab bar or a grid counts as one
/// stop (the arrow keys go inside); their items are not asked for.
pub fn out_of_keyboard_reach(window: &impl ComponentHandle, order: &[String]) -> Vec<String> {
    let usable = [
        AccessibleRole::Button,
        AccessibleRole::Checkbox,
        AccessibleRole::Switch,
        AccessibleRole::TextInput,
        AccessibleRole::Combobox,
        AccessibleRole::Slider,
        AccessibleRole::Spinbox,
    ];
    let mut missing: Vec<String> = ElementQuery::from_root(window)
        .find_all()
        .into_iter()
        .filter(|element| {
            element
                .accessible_role()
                .is_some_and(|role| usable.contains(&role))
        })
        .filter(|element| element.accessible_enabled() != Some(false))
        .filter_map(|element| element.accessible_label().map(String::from))
        .filter(|label| !order.contains(label))
        .collect();
    missing.sort();
    missing.dedup();
    missing
}

/// Places in `order` where the focus goes back up or to the left: Tab should read like the page, row
/// by row. Elements found more than once by name are skipped.
pub fn against_reading_order(window: &impl ComponentHandle, order: &[String]) -> Vec<String> {
    let place = |label: &str| {
        let found: Vec<ElementHandle> = ElementHandle::find_by_accessible_label(window, label)
            .filter(|element| {
                element
                    .accessible_role()
                    .is_some_and(|role| role != AccessibleRole::None)
            })
            .collect();
        (found.len() == 1).then(|| (found[0].absolute_position(), found[0].size()))
    };
    let mut wrong = Vec::new();
    for pair in order.windows(2) {
        let (Some((a, a_size)), Some((b, b_size))) = (place(&pair[0]), place(&pair[1])) else {
            continue;
        };
        let b_above = b.y + b_size.height <= a.y + 1.0;
        let same_row = b.y < a.y + a_size.height && a.y < b.y + b_size.height;
        let b_left = same_row && b.x + b_size.width <= a.x + 1.0;
        if b_above || b_left {
            wrong.push(format!("{} → {}", pair[0], pair[1]));
        }
    }
    wrong
}

/// How far a colour channel may be off before the pixel counts as different.
const CHANNEL_TOLERANCE: u8 = 24;
/// The same on the edge of a letter or a shape, where every version of the system smooths a little
/// differently. Only for a few pixels, at most one in [`EDGES_PER_ROUGH_ONE`]: a changed colour
/// touches all of them. A corner pixel of a letter may differ by half the range (the "E" of a heading
/// between the macOS of CI and a newer one).
const EDGE_TOLERANCE: u8 = 128;
const EDGES_PER_ROUGH_ONE: usize = 100;

/// Compares the window with the reference pictures `tests/screenshots/<name>-<look>-<shape>.png`, in
/// both looks and both shapes. See [`assert_pictures`].
pub fn assert_screenshots(window: &impl ComponentHandle, crate_dir: &str, name: &str) {
    let mut pictures = Vec::new();
    for look in [Look::Day, Look::Evening] {
        for shape in [Shape::Wide, Shape::Narrow] {
            set_look(look);
            set_shape(window, shape);
            // Colors may change gradually.
            let _ = window.window().take_snapshot();
            advance(Duration::from_secs(1));
            let picture = window.window().take_snapshot().expect("a picture");
            pictures.push((format!("{name}-{look:?}-{shape:?}").to_lowercase(), picture));
        }
    }
    set_look(Look::Day);
    assert_pictures(crate_dir, &pictures);
}

/// Compares pictures with `tests/screenshots/<name>.png`.
///
/// `crate_dir` is `env!("CARGO_MANIFEST_DIR")`. `UPDATE_SCREENSHOTS=1` writes the references instead.
/// On a difference, the picture and a map of the changed pixels are left in `target/screenshots`.
pub fn assert_pictures(crate_dir: &str, pictures: &[(String, Picture)]) {
    let update = std::env::var_os("UPDATE_SCREENSHOTS").is_some();
    let mut problems = Vec::new();
    for (name, picture) in pictures {
        let file = format!("{name}.png");
        let reference = Path::new(crate_dir).join("tests/screenshots").join(&file);
        if update {
            write(&reference, picture);
        } else if let Err(problem) = compare(&reference, picture) {
            write(&output_dir(crate_dir).join(&file), picture);
            problems.push(format!("{file}: {problem}"));
        }
    }
    assert!(
        problems.is_empty(),
        "{}\nLook at {}; if the change is wanted, run the test with UPDATE_SCREENSHOTS=1.",
        problems.join("\n"),
        output_dir(crate_dir).display()
    );
}

/// `client/target/screenshots`.
fn output_dir(crate_dir: &str) -> PathBuf {
    let client = Path::new(crate_dir)
        .ancestors()
        .find(|dir| dir.join("Cargo.lock").is_file())
        .expect("inside the workspace");
    client.join("target/screenshots")
}

/// What was drawn.
pub type Picture = SharedPixelBuffer<Rgba8Pixel>;

/// The element as it is drawn now, with `margin` pixels around it.
pub fn picture_of(window: &impl ComponentHandle, element: &ElementHandle, margin: u32) -> Picture {
    let whole = window.window().take_snapshot().expect("a picture");
    let (corner, size) = (element.absolute_position(), element.size());
    let first = |start: f32| (start as u32).saturating_sub(margin);
    let (left, top) = (first(corner.x), first(corner.y));
    let last = |start: f32, length: f32, end: u32| end.min((start + length) as u32 + margin);
    let right = last(corner.x, size.width, whole.width());
    let bottom = last(corner.y, size.height, whole.height());
    let mut picture = Picture::new(right - left, bottom - top);
    paste(&mut picture, &whole, -i64::from(left), -i64::from(top));
    picture
}

/// Puts pictures into one, as a table.
pub fn table(rows: &[Vec<Picture>]) -> Picture {
    let columns = rows.iter().map(Vec::len).max().unwrap_or_default();
    let width = |column| {
        let cells = rows.iter().filter_map(|row| row.get(column));
        cells.map(Picture::width).max().unwrap_or_default()
    };
    let widths: Vec<u32> = (0..columns).map(width).collect();
    let height = |row: &Vec<Picture>| row.iter().map(Picture::height).max().unwrap_or_default();
    let heights: Vec<u32> = rows.iter().map(height).collect();
    let mut whole = Picture::new(widths.iter().sum(), heights.iter().sum());
    let mut y = 0;
    for (row, height) in rows.iter().zip(heights) {
        let mut x = 0;
        for (cell, width) in row.iter().zip(&widths) {
            paste(&mut whole, cell, x, y);
            x += i64::from(*width);
        }
        y += i64::from(height);
    }
    whole
}

fn paste(target: &mut Picture, source: &Picture, x: i64, y: i64) {
    let (width, height) = (i64::from(target.width()), i64::from(target.height()));
    let columns = i64::from(source.width()).max(1);
    let pixels = target.make_mut_slice();
    for (index, pixel) in (0_i64..).zip(source.as_slice()) {
        let (column, row) = (index % columns + x, index / columns + y);
        if (0..width).contains(&column) && (0..height).contains(&row) {
            pixels[(row * width + column) as usize] = *pixel;
        }
    }
}

fn compare(reference: &Path, picture: &Picture) -> Result<(), String> {
    let Ok(expected) = read(reference) else {
        return Err("there is no reference picture".to_owned());
    };
    let size = |picture: &Picture| (picture.width(), picture.height());
    if size(&expected) != size(picture) {
        return Err(format!("{:?} became {:?}", size(&expected), size(picture)));
    }
    let mut map = Picture::new(picture.width(), picture.height());
    let (mut changed, mut rough, mut edges) = (0, 0, 0);
    for (index, mark) in map.make_mut_slice().iter_mut().enumerate() {
        let off = distance(expected.as_slice()[index], picture.as_slice()[index]);
        let edge = on_edge(&expected, index);
        edges += usize::from(edge);
        let different = off > CHANNEL_TOLERANCE;
        if different && edge && off <= EDGE_TOLERANCE {
            rough += 1;
        } else if different {
            changed += 1;
        }
        let shade = if different { 0 } else { 255 };
        *mark = Rgba8Pixel::new(255, shade, shade, 255);
    }
    if rough > edges / EDGES_PER_ROUGH_ONE {
        changed += rough;
    }
    if changed == 0 {
        return Ok(());
    }
    let file = reference.file_stem().unwrap().to_string_lossy();
    let client = reference.ancestors().nth(3).unwrap().to_string_lossy();
    write(
        &output_dir(&client).join(format!("{file}.changed.png")),
        &map,
    );
    Err(format!("{changed} pixels changed"))
}

/// The largest difference of a channel.
fn distance(a: Rgba8Pixel, b: Rgba8Pixel) -> u8 {
    let channels = [(a.r, b.r), (a.g, b.g), (a.b, b.b), (a.a, b.a)];
    let off = channels.into_iter().map(|(a, b)| a.abs_diff(b));
    off.max().unwrap_or_default()
}

/// Whether a neighbour has another colour.
fn on_edge(picture: &Picture, index: usize) -> bool {
    let (width, pixels) = (picture.width() as usize, picture.as_slice());
    let column = index % width;
    [
        (column > 0).then(|| index - 1),
        (column + 1 < width).then_some(index + 1),
        index.checked_sub(width),
        Some(index + width),
    ]
    .into_iter()
    .flatten()
    .filter_map(|neighbour| pixels.get(neighbour))
    .any(|neighbour| distance(pixels[index], *neighbour) > CHANNEL_TOLERANCE)
}

fn write(path: &Path, picture: &Picture) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = std::io::BufWriter::new(fs::File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, picture.width(), picture.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(picture.as_bytes()).unwrap();
}

fn read(path: &Path) -> Result<Picture, String> {
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .map_err(|error| error.to_string())?;
    let (width, height) = reader.info().size();
    let mut picture = Picture::new(width, height);
    reader
        .next_frame(picture.make_mut_bytes())
        .map_err(|error| error.to_string())?;
    Ok(picture)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Compares a picture with letters with itself after `change`, which gets position, edge and colour.
    fn after(mut change: impl FnMut(usize, bool, Rgba8Pixel) -> Rgba8Pixel) -> Result<(), String> {
        let name = "../app/tests/screenshots/shell-day-narrow.png";
        let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join(name);
        let original = read(&reference).unwrap();
        let mut picture = original.clone();
        for (index, pixel) in picture.make_mut_slice().iter_mut().enumerate() {
            *pixel = change(index, on_edge(&original, index), *pixel);
        }
        compare(&reference, &picture)
    }

    fn off_by(pixel: Rgba8Pixel, step: u8) -> Rgba8Pixel {
        let green = pixel.g.checked_sub(step).unwrap_or_else(|| pixel.g + step);
        Rgba8Pixel::new(pixel.r, green, pixel.b, pixel.a)
    }

    /// Every `nth` pixel on an edge is off by `step`.
    fn rough(nth: usize, step: u8) -> Result<(), String> {
        let mut edges = 0;
        after(|_, edge, pixel| {
            edges += usize::from(edge);
            if edge && edges % nth == 0 {
                off_by(pixel, step)
            } else {
                pixel
            }
        })
    }

    #[test]
    fn only_a_few_rough_edges_are_forgiven() {
        assert_eq!(after(|_, _, pixel| pixel), Ok(()));
        assert_eq!(rough(120, EDGE_TOLERANCE), Ok(()));
        assert!(rough(120, EDGE_TOLERANCE + 1).is_err(), "too far off");
        assert!(rough(20, CHANNEL_TOLERANCE + 1).is_err(), "too many");
        // One pixel in the middle of nothing.
        assert!(
            after(|index, _, pixel| if index == 0 { off_by(pixel, 25) } else { pixel }).is_err()
        );
    }
}
