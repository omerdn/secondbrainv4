//! `Y4`: card pictures come only from https addresses and within the size limits.

use super::*;

fn png(width: u32, height: u32) -> Vec<u8> {
    let picture = image::RgbaImage::from_pixel(width, height, image::Rgba([200, 100, 50, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

#[test]
fn only_https_pictures_are_fetched() {
    assert!(allowed("https://i.ytimg.com/vi/x/hqdefault.jpg").is_some());
    for address in [
        "http://a.dev/x.png",
        "file:///etc/passwd",
        "data:image/png;base64,AAAA",
        "javascript:alert(1)",
        "https://",
        "/x.png",
    ] {
        assert!(allowed(address).is_none(), "{address}");
    }
}

#[test]
fn a_picture_is_made_small_for_its_card() {
    let picture = decode(&png(1200, 600)).unwrap();
    assert_eq!((picture.width, picture.height), (SHOWN_WIDTH, 240));
    assert_eq!(picture.rgba.len(), (SHOWN_WIDTH * 240 * 4) as usize);
    let small = decode(&png(40, 30)).unwrap();
    assert_eq!((small.width, small.height), (40, 30));
}

#[test]
fn what_is_too_big_or_not_a_picture_is_left_out() {
    assert_eq!(decode(&png(MAX_SIDE + 1, 2)), None);
    assert_eq!(decode(b"<html>not a picture</html>"), None);
    assert_eq!(decode(&[]), None);
}
