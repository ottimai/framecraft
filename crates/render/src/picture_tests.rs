use framecraft_geom::{Rect, Vec2};

use super::{Color, Item, MAX_PICTURE_BYTES, Picture, PictureKind, RenderError, Scene, font, rasterize};

/// A `w` × `h` PNG of one colour.
pub fn png_of(w: u32, h: u32, c: Color) -> Vec<u8> {
    let mut p = tiny_skia::Pixmap::new(w, h).unwrap();
    p.fill(tiny_skia::Color::from_rgba8(c.r, c.g, c.b, c.a));
    p.encode_png().unwrap()
}

/// An 8 × 8 mid-grey baseline JPEG, written by hand: one quantisation table, a one-code DC and AC
/// table and a single block whose DC difference is 0 and whose AC is end-of-block.
pub fn tiny_jpeg() -> Vec<u8> {
    let mut j = vec![0xFF, 0xD8];
    j.extend([0xFF, 0xDB, 0x00, 0x43, 0x00]);
    j.extend([1u8; 64]);
    j.extend([0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x08, 0x00, 0x08, 0x01, 0x01, 0x11, 0x00]);
    for class in [0x00, 0x10] {
        j.extend([0xFF, 0xC4, 0x00, 0x14, class, 0x01]);
        j.extend([0u8; 15]);
        j.push(0x00);
    }
    j.extend([0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);
    j.push(0x3F);
    j.extend([0xFF, 0xD9]);
    j
}

#[test]
fn a_png_is_measured_from_its_header() {
    let p = Picture::new(png_of(40, 20, Color::rgb(200, 0, 0))).unwrap();
    assert_eq!((p.kind(), p.width(), p.height()), (PictureKind::Png, 40, 20));
}

#[test]
fn a_jpeg_is_measured_from_its_frame_header() {
    let p = Picture::new(tiny_jpeg()).unwrap();
    assert_eq!((p.kind(), p.width(), p.height()), (PictureKind::Jpeg, 8, 8));
}

#[test]
fn other_files_and_broken_headers_are_refused() {
    for bad in [b"GIF89a".to_vec(), Vec::new(), b"\x89PNG\r\n\x1a\n".to_vec(), vec![0xFF, 0xD8, 0xFF], vec![0xFF, 0xD8, 0xFF, 0xDA, 0, 2]] {
        assert!(matches!(Picture::new(bad), Err(RenderError::Invalid(_))));
    }
    // A JPEG segment that claims to be shorter than its own length field.
    assert!(Picture::new(vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x01]).is_err());
}

#[test]
fn a_png_that_cannot_be_decoded_is_refused() {
    let mut b = png_of(4, 4, Color::BLACK);
    let n = b.len();
    for x in &mut b[40..n - 12] {
        *x = 0x55;
    }
    assert!(matches!(Picture::new(b), Err(RenderError::Invalid(_))));
}

#[test]
fn huge_pictures_are_refused() {
    let mut big = png_of(1, 1, Color::BLACK);
    big[16..20].copy_from_slice(&100_000u32.to_be_bytes());
    assert!(matches!(Picture::new(big), Err(RenderError::TooLarge(100_000, 1))));
    let mut zero = tiny_jpeg();
    let sof = zero.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    zero[sof + 5..sof + 7].copy_from_slice(&[0, 0]);
    assert!(matches!(Picture::new(zero), Err(RenderError::TooLarge(8, 0))));
    let mut long = vec![0xFF, 0xD8];
    long.resize(MAX_PICTURE_BYTES + 1, 0);
    assert!(Picture::new(long).is_err());
}

#[test]
fn a_picture_keeps_its_proportions_in_its_room() {
    let p = Picture::new(png_of(40, 20, Color::BLACK)).unwrap();
    let r = p.fit(Rect::new(0.0, 0.0, 100.0, 100.0));
    assert_eq!((r.x0, r.y0, r.x1, r.y1), (0.0, 25.0, 100.0, 75.0));
    let r = p.fit(Rect::new(10.0, 0.0, 110.0, 20.0));
    assert_eq!((r.x0, r.y0, r.x1, r.y1), (40.0, 0.0, 80.0, 20.0));
}

#[test]
fn a_placed_scene_moves_its_pictures() {
    let pic = Picture::new(png_of(10, 10, Color::BLACK)).unwrap();
    let mut inner = Scene::new(50.0, 50.0);
    inner.image(&pic, Rect::new(0.0, 0.0, 10.0, 10.0));
    inner.image(&pic, Rect::new(0.0, 0.0, f64::NAN, 10.0));
    assert_eq!(inner.items.len(), 1, "a room that is not finite draws nothing");
    let mut outer = Scene::new(100.0, 100.0);
    outer.place(&inner, Vec2::new(30.0, 40.0));
    let Some(Item::Image { rect, picture }) = outer.items.first() else { panic!("no picture") };
    assert_eq!((rect.x0, rect.y0, rect.x1, rect.y1), (30.0, 40.0, 40.0, 50.0));
    assert_eq!(*picture, pic);
}

#[test]
fn a_png_is_drawn_and_a_jpeg_marked() {
    let red = Picture::new(png_of(4, 4, Color::rgb(255, 0, 0))).unwrap();
    let mut s = Scene::new(20.0, 10.0);
    s.image(&red, Rect::new(0.0, 0.0, 10.0, 10.0));
    s.image(&Picture::new(tiny_jpeg()).unwrap(), Rect::new(10.0, 0.0, 20.0, 10.0));
    let px = rasterize(&s, 2.0, Some(Color::WHITE)).unwrap();
    let at = |x: u32, y: u32| px.pixel(x, y).map(|c| (c.red(), c.green(), c.blue())).unwrap();
    assert_eq!(at(10, 10), (255, 0, 0), "the PNG covers its box");
    let jpeg = at(30, 4);
    assert!(jpeg != (255, 255, 255) && jpeg != (255, 0, 0), "the JPEG's box is marked: {jpeg:?}");
}

#[test]
fn text_wraps_between_words_and_keeps_its_own_breaks() {
    let size = 10.0;
    let w = font::measure("alpha beta", size).max(font::measure("gamma delta", size)) + 0.01;
    assert!(font::measure("alpha beta gamma", size) > w);
    assert_eq!(font::wrap("alpha beta gamma delta", size, w), ["alpha beta", "gamma delta"]);
    assert_eq!(font::wrap("one\n\ntwo", size, 1000.0), ["one", "", "two"]);
    for line in font::wrap("a fairly long sentence that has to wrap more than once", size, 60.0) {
        assert!(font::measure(&line, size) <= 60.0, "{line:?}");
    }
}

#[test]
fn a_word_longer_than_the_line_is_broken_between_letters() {
    let size = 10.0;
    let w = font::measure("abcd", size) + 0.01;
    let lines = font::wrap("abcdefghij", size, w);
    assert_eq!(lines.concat(), "abcdefghij");
    assert!(lines.len() >= 3 && lines.iter().all(|l| font::measure(l, size) <= w), "{lines:?}");
    // A line too narrow for one letter still makes progress.
    assert_eq!(font::wrap("abc", size, 0.1), ["a", "b", "c"]);
    assert_eq!(font::wrap("x y", size, f64::NAN), ["x y"]);
    assert!(font::wrap(&"word ".repeat(20_000), size, 1.0).len() <= font::MAX_LINES);
}
