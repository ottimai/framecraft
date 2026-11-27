//! Pictures placed in a drawing: a PNG or JPEG file's bytes, checked and measured once. The PDF
//! writer embeds the bytes as they are (a JPEG is passed through, a PNG re-compressed); the
//! rasteriser draws a PNG and marks where a JPEG goes.

use std::fmt;
use std::sync::Arc;

use framecraft_geom::{Point, Rect};

use crate::RenderError;

/// The largest picture file (16 MiB).
pub const MAX_PICTURE_BYTES: usize = 16 * 1024 * 1024;
/// The longest side of a picture (px).
pub const MAX_PICTURE_SIDE: u32 = 16_384;
/// The most pixels in a picture: 32 Mpx, 128 MiB decoded.
pub const MAX_PICTURE_PIXELS: u64 = 32 * 1024 * 1024;

/// A picture's file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PictureKind {
    Png,
    Jpeg,
}

/// A PNG or JPEG picture: the file's bytes, shared, with its size in pixels.
#[derive(Clone)]
pub struct Picture {
    bytes: Arc<Vec<u8>>,
    kind: PictureKind,
    width: u32,
    height: u32,
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Picture")
            .field("kind", &self.kind)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

impl PartialEq for Picture {
    fn eq(&self, other: &Picture) -> bool {
        Arc::ptr_eq(&self.bytes, &other.bytes) || (self.kind == other.kind && self.bytes == other.bytes)
    }
}

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

impl Picture {
    /// A picture from a PNG or JPEG file's bytes: the format is told by the content, the size read
    /// from the header and checked against the caps. A PNG is decoded once to make sure it can be.
    pub fn new(bytes: Vec<u8>) -> Result<Picture, RenderError> {
        if bytes.len() > MAX_PICTURE_BYTES {
            return Err(RenderError::Invalid(format!("the picture is larger than {} MiB", MAX_PICTURE_BYTES / (1024 * 1024))));
        }
        let (kind, width, height) = if bytes.starts_with(PNG_SIGNATURE) {
            let (w, h) = png_size(&bytes).ok_or_else(|| RenderError::Invalid("the PNG picture has no readable header".into()))?;
            (PictureKind::Png, w, h)
        } else if bytes.starts_with(&[0xFF, 0xD8]) {
            let (w, h) = jpeg_size(&bytes).ok_or_else(|| RenderError::Invalid("the JPEG picture has no readable header".into()))?;
            (PictureKind::Jpeg, w, h)
        } else {
            return Err(RenderError::Invalid("the picture is not a PNG or a JPEG".into()));
        };
        if width == 0
            || height == 0
            || width > MAX_PICTURE_SIDE
            || height > MAX_PICTURE_SIDE
            || u64::from(width) * u64::from(height) > MAX_PICTURE_PIXELS
        {
            return Err(RenderError::TooLarge(width, height));
        }
        let picture = Picture { bytes: Arc::new(bytes), kind, width, height };
        if kind == PictureKind::Png && picture.decode().is_none() {
            return Err(RenderError::Invalid("the PNG picture cannot be decoded".into()));
        }
        Ok(picture)
    }

    pub fn kind(&self) -> PictureKind {
        self.kind
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The file's bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The file's bytes, shared.
    pub fn shared(&self) -> Arc<Vec<u8>> {
        Arc::clone(&self.bytes)
    }

    /// The largest rectangle with the picture's proportions centred in `room`.
    pub fn fit(&self, room: Rect) -> Rect {
        let (w, h) = (room.width().max(0.0), room.height().max(0.0));
        let aspect = f64::from(self.width) / f64::from(self.height);
        let (fw, fh) = if w / aspect <= h { (w, w / aspect) } else { (h * aspect, h) };
        let c = room.center();
        Rect::from_center_size(Point::new(c.x, c.y), (fw, fh))
    }

    /// The pixels of a PNG; `None` for a JPEG or when they cannot be decoded.
    pub(crate) fn decode(&self) -> Option<tiny_skia::Pixmap> {
        match self.kind {
            PictureKind::Png => tiny_skia::Pixmap::decode_png(&self.bytes).ok(),
            PictureKind::Jpeg => None,
        }
    }
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    let s = b.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    let s = b.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([s[0], s[1]]))
}

/// A PNG's size from its IHDR chunk, which must come first.
fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.get(12..16)? != b"IHDR" {
        return None;
    }
    Some((be32(b, 16)?, be32(b, 20)?))
}

/// A JPEG's size from its first frame header (SOF0–SOF15 but DHT, JPG and DAC).
fn jpeg_size(b: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2usize;
    // Every segment moves `i` forward, so this ends; the cap only bounds a hostile file's cost.
    for _ in 0..100_000 {
        if *b.get(i)? != 0xFF {
            return None;
        }
        let marker = *b.get(i + 1)?;
        match marker {
            0xFF => i += 1,
            0x01 | 0xD0..=0xD8 => i += 2,
            0xD9 | 0xDA => return None,
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                let h = be16(b, i + 5)?;
                let w = be16(b, i + 7)?;
                return Some((u32::from(w), u32::from(h)));
            }
            _ => {
                let len = usize::from(be16(b, i + 2)?);
                if len < 2 {
                    return None;
                }
                i = i.checked_add(2 + len)?;
            }
        }
    }
    None
}
