//! SekaiStickers' picture: a character with a line of words over it, as the original's canvas draws it.

use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont as _, point};
use image::{Rgba, RgbaImage, imageops::{FilterType, resize}};

pub struct Words<'a> {
    pub text: &'a str,
    pub x: f32,
    pub y: f32,
    /// In tenths of a radian.
    pub turn: f32,
    pub size: f32,
    pub color: [u8; 3],
}

const WIDTH: u32 = 296;
const HEIGHT: u32 = 256;

/// How much of each pixel the words cover, turned around their middle.
fn cover(font: &FontRef<'_>, words: &Words<'_>) -> Vec<f32> {
    let mut covered = vec![0f32; (WIDTH * HEIGHT) as usize];
    let scaled = font.as_scaled(PxScale::from(words.size * 1.3));
    let (sin, cos) = (words.turn / 10.0).sin_cos();
    for (row, line) in words.text.lines().enumerate() {
        let wide: f32 = line.chars().map(|c| scaled.h_advance(scaled.glyph_id(c))).sum();
        let (mut x, y) = (-wide / 2.0, row as f32 * words.size);
        for c in line.chars() {
            let glyph = scaled.glyph_id(c).with_scale_and_position(PxScale::from(words.size * 1.3), point(x, y));
            x += scaled.h_advance(scaled.glyph_id(c));
            let Some(outline) = font.outline_glyph(glyph) else { continue };
            let at = outline.px_bounds().min;
            outline.draw(|dx, dy, amount| {
                let (gx, gy) = (at.x + dx as f32, at.y + dy as f32);
                let (px, py) = (words.x + gx * cos - gy * sin, words.y + gx * sin + gy * cos);
                // A turned pixel falls between four.
                for (ox, oy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let (cx, cy) = (px.floor() + ox, py.floor() + oy);
                    let share = (1.0 - (px - cx).abs()) * (1.0 - (py - cy).abs());
                    if cx >= 0.0 && cy >= 0.0 && cx < WIDTH as f32 && cy < HEIGHT as f32 {
                        let spot = &mut covered[(cy as u32 * WIDTH + cx as u32) as usize];
                        *spot = (*spot + amount * share.max(0.0)).min(1.0);
                    }
                }
            });
        }
    }
    covered
}

pub fn picture(character: &[u8], font: &[u8], words: &Words<'_>) -> Result<Vec<u8>, String> {
    let font = FontRef::try_from_slice(font).map_err(|_| "The font can't be read")?;
    let drawn = image::load_from_memory(character).map_err(|_| "The character's picture can't be read")?.to_rgba8();
    let mut out = RgbaImage::new(WIDTH, HEIGHT);
    let scale = (WIDTH as f32 / drawn.width() as f32).min(HEIGHT as f32 / drawn.height() as f32);
    let (wide, high) = ((drawn.width() as f32 * scale) as u32, (drawn.height() as f32 * scale) as u32);
    image::imageops::overlay(&mut out, &resize(&drawn, wide.max(1), high.max(1), FilterType::Triangle), i64::from((WIDTH - wide) / 2), i64::from((HEIGHT - high) / 2));
    let covered = cover(&font, words);
    let mut lay = |x: u32, y: u32, color: [u8; 3], amount: f32| {
        let pixel = out.get_pixel_mut(x, y);
        let under = f32::from(pixel.0[3]) / 255.0 * (1.0 - amount);
        let all = amount + under;
        if all > 0.0 {
            let mix = |new: u8, old: u8| ((f32::from(new) * amount + f32::from(old) * under) / all) as u8;
            *pixel = Rgba([mix(color[0], pixel.0[0]), mix(color[1], pixel.0[1]), mix(color[2], pixel.0[2]), (all * 255.0) as u8]);
        }
    };
    // The white edge first, as wide as the original's 9 pixel stroke.
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let mut edge = 0f32;
            for oy in -4i32..=4 {
                for ox in -4i32..=4 {
                    let (nx, ny) = (x as i32 + ox, y as i32 + oy);
                    if ox * ox + oy * oy <= 20 && nx >= 0 && ny >= 0 && nx < WIDTH as i32 && ny < HEIGHT as i32 {
                        edge = edge.max(covered[(ny as u32 * WIDTH + nx as u32) as usize]);
                    }
                }
            }
            if edge > 0.0 {
                lay(x, y, [255; 3], edge);
            }
            let amount = covered[(y * WIDTH + x) as usize];
            if amount > 0.0 {
                lay(x, y, words.color, amount);
            }
        }
    }
    let mut png = std::io::Cursor::new(Vec::new());
    out.write_to(&mut png, image::ImageFormat::Png).map_err(|err| err.to_string())?;
    Ok(png.into_inner())
}
