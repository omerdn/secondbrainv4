//! An image made on the device (PRD `OZ2`, `OZ6`): drawn from SVG with the app's own fonts, then
//! saved on the desktop or handed to the phone's share screen. Nothing is sent to the server.

use std::path::PathBuf;

use resvg::{tiny_skia, usvg};

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "ios")]
mod apple;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod desktop;

/// The fonts an image may name: Figtree for text, Bricolage Grotesque for headings.
const FONTS: [&[u8]; 4] = [
    include_bytes!("../../ui/fonts/Figtree-Regular.ttf"),
    include_bytes!("../../ui/fonts/Figtree-SemiBold.ttf"),
    include_bytes!("../../ui/fonts/BricolageGrotesque-SemiBold.ttf"),
    include_bytes!("../../ui/fonts/BricolageGrotesque-Bold.ttf"),
];

/// Draws `svg` as PNG. Slow: call it away from the UI thread.
pub fn png(svg: &str) -> Option<Vec<u8>> {
    let mut options = usvg::Options::default();
    let fonts = options.fontdb_mut();
    for font in FONTS {
        fonts.load_font_data(font.to_vec());
    }
    fonts.set_sans_serif_family("Figtree");
    let tree = usvg::Tree::from_str(svg, &options).ok()?;
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())?;
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().ok()
}

/// What became of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shared {
    /// Saved in the user's downloads, at this path (desktop).
    Saved(PathBuf),
    /// The share screen is open; what the user does there is theirs (phone).
    Opened,
}

/// Why an image went nowhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareError {
    /// This system version has no way without a new permission (Android 8 and 9).
    Unsupported,
    Failed,
}

/// Saves or shares a PNG named `name` (without its extension). On iOS call it on the main thread.
pub fn share_png(png: &[u8], name: &str) -> Result<Shared, ShareError> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    return desktop::save(png, name).map(Shared::Saved);
    #[cfg(target_os = "ios")]
    return apple::share(png, name).map(|()| Shared::Opened);
    #[cfg(target_os = "android")]
    return android::share(png, name).map(|()| Shared::Opened);
    #[cfg(not(any(
        target_os = "macos",
        target_os = "windows",
        target_os = "ios",
        target_os = "android"
    )))]
    {
        let _ = (png, name);
        Err(ShareError::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oz6_an_image_is_drawn_on_the_device() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">
<rect width="100%" height="100%" fill="#14120F"/>
<text x="10" y="60" font-family="Figtree" font-size="40" fill="#FFFFFF">Haftam</text>
</svg>"##;
        let png = png(svg).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        // The text was drawn with the bundled font: some pixels are light.
        let picture = tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_eq!((picture.width(), picture.height()), (200, 100));
        assert!(picture.pixels().iter().any(|pixel| pixel.red() > 200));
    }

    #[test]
    fn broken_svg_draws_nothing() {
        assert_eq!(png("<svg"), None);
    }
}
