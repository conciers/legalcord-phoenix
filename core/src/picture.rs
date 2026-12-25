//! GIFs and collages, drawn from scratch: the petting hand is made of shapes.

use std::io::Cursor;

use image::{
    AnimationDecoder, Delay, DynamicImage, Frame, ImageFormat, ImageReader, Limits, Rgba,
    RgbaImage, codecs::gif::{GifDecoder, GifEncoder, Repeat}, imageops::{self, FilterType},
};

/// Largest side of a picture this makes. Bigger GIFs take too long in the client.
pub const LARGEST: u32 = 512;
const FRAMES: u32 = 8;

fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 << 20);
    limits
}

pub fn open(bytes: &[u8]) -> Result<DynamicImage, String> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "That file can't be read")?;
    if reader.format().is_none() {
        return Err("Use a PNG, JPEG, WebP or GIF image".to_owned());
    }
    reader.limits(limits());
    reader.decode().map_err(|err| format!("That image can't be read ({err})"))
}

fn encode(frames: Vec<RgbaImage>, delay_ms: u32) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = GifEncoder::new_with_speed(&mut out, 10);
        let fail = |err| format!("Couldn't make the GIF ({err})");
        encoder.set_repeat(Repeat::Infinite).map_err(fail)?;
        for frame in frames {
            let delay = Delay::from_numer_denom_ms(delay_ms, 1);
            encoder.encode_frame(Frame::from_parts(frame, 0, 0, delay)).map_err(fail)?;
        }
    }
    Ok(out)
}

/// The size asked for, keeping proportions when one side is missing, and never
/// past [`LARGEST`].
#[must_use]
pub fn fit(from: (u32, u32), width: Option<u32>, height: Option<u32>) -> (u32, u32) {
    let (w, h) = (f64::from(from.0.max(1)), f64::from(from.1.max(1)));
    let (w, h) = match (width, height) {
        (Some(width), Some(height)) => (f64::from(width), f64::from(height)),
        (Some(width), None) => (f64::from(width), h * f64::from(width) / w),
        (None, Some(height)) => (w * f64::from(height) / h, f64::from(height)),
        (None, None) => (w, h),
    };
    let shrink = (f64::from(LARGEST) / w.max(h)).min(1.0);
    let side = |value: f64| ((value * shrink).round() as u32).max(1);
    (side(w), side(h))
}

/// `/imgtogif`: a GIF of `bytes`. An animated GIF keeps its first frame.
pub fn to_gif(bytes: &[u8], width: Option<u32>, height: Option<u32>) -> Result<Vec<u8>, String> {
    let picture = open(bytes)?;
    let (w, h) = fit((picture.width(), picture.height()), width, height);
    encode(vec![picture.resize_exact(w, h, FilterType::Triangle).to_rgba8()], 100)
}

/// How far point `p` is from the segment `a`-`b`.
fn to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = (dx * dx + dy * dy).max(f32::EPSILON);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0);
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}

/// A mitten-like hand from above: a palm, four fingers and a sleeve, as thick
/// lines in a unit square. `drop` moves it down and `curl` bends the fingers.
fn hand(canvas: &mut RgbaImage, drop: f32, curl: f32) {
    const SKIN: [u8; 3] = [255, 214, 170];
    const EDGE: [u8; 3] = [92, 58, 40];
    const SLEEVE: [u8; 3] = [70, 130, 180];
    let palm = (0.64, 0.17 + drop);
    let mut parts = vec![((palm.0 - 0.05, palm.1), (palm.0 + 0.06, palm.1 + 0.01), 0.105, SKIN)];
    for finger in 0..4u8 {
        let spread = f32::from(finger) * 0.052;
        let tip = (0.33 + spread * 0.9, 0.16 + drop + spread * 0.75 + curl);
        parts.push(((palm.0 - 0.06, palm.1 - 0.05 + spread * 0.65), tip, 0.036, SKIN));
    }
    let sleeve = ((palm.0 + 0.17, palm.1 - 0.02), (1.05, palm.1 - 0.12), 0.1, SLEEVE);
    let side = canvas.width() as f32;
    for (x, y, pixel) in canvas.enumerate_pixels_mut() {
        let p = ((x as f32 + 0.5) / side, (y as f32 + 0.5) / side);
        let depth = |part: &((f32, f32), (f32, f32), f32, [u8; 3])| to_segment(p, part.0, part.1) - part.2;
        let skin = parts.iter().map(depth).fold(f32::MAX, f32::min);
        let cuff = depth(&sleeve);
        let color = if skin < 0.0 { SKIN } else if cuff < 0.0 { sleeve.3 } else { EDGE };
        if skin.min(cuff) < 0.014 {
            *pixel = Rgba([color[0], color[1], color[2], 255]);
        }
    }
}

/// `/petpet`: `bytes` being patted by a hand.
pub fn petpet(bytes: &[u8], side: u32, delay_ms: u32) -> Result<Vec<u8>, String> {
    let side = side.clamp(16, LARGEST);
    let face = open(bytes)?.resize_to_fill(side, side, FilterType::Triangle).to_rgba8();
    let frames = (0..FRAMES)
        .map(|index| {
            // 0 with the hand up, 1 with it pressed down.
            let turn = index as f32 / FRAMES as f32 * std::f32::consts::TAU;
            let press = (1.0 - turn.cos()) / 2.0;
            let full = side as f32;
            let (w, h) = (full * (0.76 + 0.1 * press), full * (0.76 - 0.16 * press));
            let squashed = imageops::resize(&face, w as u32 + 1, h as u32 + 1, FilterType::Triangle);
            let mut canvas = RgbaImage::new(side, side);
            let (x, y) = ((full - w) / 2.0, full - h);
            imageops::overlay(&mut canvas, &squashed, x as i64, y as i64);
            hand(&mut canvas, 0.02 + 0.16 * press, 0.05 * press);
            // GIFs have no half-transparent pixels.
            for pixel in canvas.pixels_mut() {
                pixel.0[3] = if pixel.0[3] < 128 { 0 } else { 255 };
            }
            canvas
        })
        .collect();
    encode(frames, delay_ms.max(20))
}

/// Circles `(x, y, radius)` for `radii`, biggest first: each goes to the free
/// spot nearest the middle along a spiral.
#[must_use]
pub fn pack(radii: &[f32]) -> Vec<(f32, f32, f32)> {
    const GAP: f32 = 8.0;
    let mut placed: Vec<(f32, f32, f32)> = Vec::with_capacity(radii.len());
    for &radius in radii {
        let mut angle = 0.0f32;
        let spot = loop {
            let (x, y) = (angle * 4.0 * angle.cos(), angle * 4.0 * angle.sin());
            let free = placed.iter().all(|&(px, py, pr)| (px - x).hypot(py - y) >= pr + radius + GAP);
            if free {
                break (x, y, radius);
            }
            angle += 0.12;
        };
        placed.push(spot);
    }
    placed
}

/// `/friendcloud`: round avatars sized by `weight` (0 to 1), as a PNG. Pictures
/// that can't be read become plain discs.
pub fn cloud(people: &[(Option<Vec<u8>>, f32)]) -> Result<Vec<u8>, String> {
    const MARGIN: f32 = 24.0;
    let radii: Vec<f32> = people.iter().map(|(_, weight)| 34.0 + 46.0 * weight.clamp(0.0, 1.0)).collect();
    let spots = pack(&radii);
    let reach = |axis: fn(&(f32, f32, f32)) -> f32| {
        let low = spots.iter().map(|s| axis(s) - s.2).fold(f32::MAX, f32::min);
        let high = spots.iter().map(|s| axis(s) + s.2).fold(f32::MIN, f32::max);
        (low - MARGIN, (high - low + 2.0 * MARGIN).ceil() as u32)
    };
    if spots.is_empty() {
        return Err("There is nobody to draw".to_owned());
    }
    let ((left, width), (top, height)) = (reach(|s| s.0), reach(|s| s.1));
    let mut canvas = RgbaImage::new(width, height);
    for ((picture, _), (x, y, radius)) in people.iter().zip(spots) {
        let side = (radius * 2.0) as u32;
        let avatar = picture
            .as_deref()
            .and_then(|bytes| open(bytes).ok())
            .map(|avatar| avatar.resize_to_fill(side, side, FilterType::Triangle).to_rgba8())
            .unwrap_or_else(|| RgbaImage::from_pixel(side, side, Rgba([88, 101, 120, 255])));
        for (px, py, pixel) in avatar.enumerate_pixels() {
            let from = (px as f32 + 0.5 - radius).hypot(py as f32 + 0.5 - radius);
            let cover = (radius - from).clamp(0.0, 1.0);
            if cover > 0.0 {
                let mut pixel = *pixel;
                pixel.0[3] = (f32::from(pixel.0[3]) * cover) as u8;
                canvas.put_pixel((x - radius - left) as u32 + px, (y - radius - top) as u32 + py, pixel);
            }
        }
    }
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(canvas)
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|err| format!("Couldn't draw the cloud ({err})"))?;
    Ok(out.into_inner())
}

/// How many frames a GIF has.
pub fn frames(bytes: &[u8]) -> Result<usize, String> {
    let decoder = GifDecoder::new(Cursor::new(bytes)).map_err(|err| err.to_string())?;
    Ok(decoder.into_frames().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let picture = RgbaImage::from_fn(w, h, |x, y| Rgba([(x * 5) as u8, (y * 5) as u8, 160, 255]));
        let mut out = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(picture).write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn pets_in_eight_looping_frames() {
        let gif = petpet(&png(50, 40), 128, 20).unwrap();
        assert_eq!(frames(&gif).unwrap(), FRAMES as usize);
        assert_eq!(open(&gif).unwrap().width(), 128);
        if let Some(dir) = std::env::var_os("PREVIEW_DIR") {
            std::fs::write(std::path::Path::new(&dir).join("petpet.gif"), &gif).unwrap();
            let people: Vec<_> = (0..14u8).map(|i| ((i % 4 != 0).then(|| png(60, 60)), 1.0 - f32::from(i) / 14.0)).collect();
            std::fs::write(std::path::Path::new(&dir).join("cloud.png"), cloud(&people).unwrap()).unwrap();
        }
    }

    #[test]
    fn converts_and_scales() {
        let gif = to_gif(&png(60, 30), Some(20), None).unwrap();
        let back = open(&gif).unwrap();
        assert_eq!((back.width(), back.height()), (20, 10));
        assert_eq!(fit((4000, 2000), None, None), (512, 256));
        assert_eq!(fit((10, 10), Some(0), None), (1, 1));
    }

    #[test]
    fn refuses_what_is_not_an_image() {
        assert!(open(b"hello").is_err());
        assert!(petpet(b"", 128, 20).is_err());
    }

    #[test]
    fn packs_without_overlap() {
        let spots = pack(&[80.0; 40]);
        for (at, a) in spots.iter().enumerate() {
            for b in &spots[..at] {
                assert!((a.0 - b.0).hypot(a.1 - b.1) >= a.2 + b.2);
            }
        }
        assert!(cloud(&[]).is_err());
    }
}
