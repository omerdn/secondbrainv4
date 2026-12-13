//! Windows without a screen: finding and using elements, and comparing screenshots.
//!
//! Every test calls [`start`] first. There is no event loop and time stands still until [`advance`],
//! so tests neither wait nor race, and each `#[test]` has its own application.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use i_slint_backend_testing::{TestingBackend, TestingBackendOptions, mock_elapsed_time};
use i_slint_core::items::ColorScheme;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalSize, Rgba8Pixel, SharedPixelBuffer, SharedString};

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
    let found: Vec<_> = ElementHandle::find_by_accessible_label(window, label).collect();
    assert_eq!(found.len(), 1, "elements called {label:?}");
    found.into_iter().next().unwrap()
}

/// Presses and releases in the middle of the element, with the mouse or a finger.
pub fn click(element: &ElementHandle) {
    element.mock_single_click(PointerEventButton::Left);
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

/// How far a colour channel may be off before the pixel counts as different: the smoothing of letters
/// is not the same in every version of the system.
const CHANNEL_TOLERANCE: u8 = 24;

/// Compares the window with the reference pictures `tests/screenshots/<name>-<look>-<shape>.png`, in
/// both looks and both shapes.
///
/// `crate_dir` is `env!("CARGO_MANIFEST_DIR")`. `UPDATE_SCREENSHOTS=1` writes the references instead.
/// On a difference, the picture and a map of the changed pixels are left in `target/screenshots`.
pub fn assert_screenshots(window: &impl ComponentHandle, crate_dir: &str, name: &str) {
    let update = std::env::var_os("UPDATE_SCREENSHOTS").is_some();
    let mut problems = Vec::new();
    for look in [Look::Day, Look::Evening] {
        for shape in [Shape::Wide, Shape::Narrow] {
            set_look(look);
            set_shape(window, shape);
            let picture = window.window().take_snapshot().expect("a picture");
            let file = format!("{name}-{look:?}-{shape:?}.png").to_lowercase();
            let reference = Path::new(crate_dir).join("tests/screenshots").join(&file);
            if update {
                write(&reference, &picture);
            } else if let Err(problem) = compare(&reference, &picture) {
                let output = output_dir(crate_dir);
                write(&output.join(&file), &picture);
                problems.push(format!("{file}: {problem}"));
            }
        }
    }
    set_look(Look::Day);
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

type Picture = SharedPixelBuffer<Rgba8Pixel>;

fn compare(reference: &Path, picture: &Picture) -> Result<(), String> {
    let Ok(expected) = read(reference) else {
        return Err("there is no reference picture".to_owned());
    };
    let size = |picture: &Picture| (picture.width(), picture.height());
    if size(&expected) != size(picture) {
        return Err(format!("{:?} became {:?}", size(&expected), size(picture)));
    }
    let differs = |a: &Rgba8Pixel, b: &Rgba8Pixel| {
        [(a.r, b.r), (a.g, b.g), (a.b, b.b), (a.a, b.a)]
            .into_iter()
            .any(|(a, b)| a.abs_diff(b) > CHANNEL_TOLERANCE)
    };
    let mut map = Picture::new(picture.width(), picture.height());
    let mut changed = 0;
    let pixels = expected.as_slice().iter().zip(picture.as_slice());
    for (mark, (a, b)) in map.make_mut_slice().iter_mut().zip(pixels) {
        let different = differs(a, b);
        changed += usize::from(different);
        let shade = if different { 0 } else { 255 };
        *mark = Rgba8Pixel::new(255, shade, shade, 255);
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
