//! Quoter's picture: an avatar fading into black beside the words and who said them.

use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont as _, point};
use image::{Rgb, RgbImage, imageops::{FilterType, resize}};

const WIDTH: u32 = 1200;
const HEIGHT: u32 = 600;
const LEFT: f32 = 560.0;
const ROOM: f32 = 580.0;

fn width(font: &FontRef<'_>, size: f32, text: &str) -> f32 {
    let font = font.as_scaled(PxScale::from(size));
    text.chars().map(|c| font.h_advance(font.glyph_id(c))).sum()
}

fn wrap(font: &FontRef<'_>, size: f32, text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let mut word = word.to_owned();
            let longer = if line.is_empty() { word.clone() } else { format!("{line} {word}") };
            if width(font, size, &longer) <= ROOM {
                line = longer;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            while width(font, size, &word) > ROOM {
                let mut end = 0;
                for (at, c) in word.char_indices() {
                    if width(font, size, &word[..at + c.len_utf8()]) > ROOM && at > 0 {
                        break;
                    }
                    end = at + c.len_utf8();
                }
                lines.push(word[..end].to_owned());
                word.drain(..end);
            }
            line = word;
        }
        lines.push(line);
    }
    lines
}

fn draw(picture: &mut RgbImage, font: &FontRef<'_>, size: f32, text: &str, y: f32, shade: f32) {
    let scaled = font.as_scaled(PxScale::from(size));
    let mut x = LEFT + (ROOM - width(font, size, text)) / 2.0;
    for c in text.chars() {
        let glyph = scaled.glyph_id(c).with_scale_and_position(size, point(x, y));
        x += scaled.h_advance(scaled.glyph_id(c));
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let at = outline.px_bounds().min;
        outline.draw(|dx, dy, cover| {
            let (px, py) = (at.x as i64 + i64::from(dx), at.y as i64 + i64::from(dy));
            if let (Ok(px), Ok(py)) = (u32::try_from(px), u32::try_from(py))
                && let Some(pixel) = picture.get_pixel_mut_checked(px, py)
            {
                pixel.0 = pixel.0.map(|part| (f32::from(part) * (1.0 - cover) + shade * cover) as u8);
            }
        });
    }
}

/// A PNG of `text` said by `name`, whose avatar is the image file `avatar`.
pub fn picture(avatar: &[u8], text: &str, name: &str, gray: bool) -> Result<Vec<u8>, String> {
    let font = FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).map_err(|err| err.to_string())?;
    let face = image::load_from_memory(avatar).map_err(|_| "The avatar can't be read".to_owned())?.to_rgb8();
    let face = resize(&face, HEIGHT, HEIGHT, FilterType::Triangle);
    let mut picture = RgbImage::new(WIDTH, HEIGHT);
    for (x, y, pixel) in face.enumerate_pixels() {
        let fade = 1.0 - (x as f32 / HEIGHT as f32).powi(2);
        let [r, g, b] = pixel.0.map(f32::from);
        let even = 0.299 * r + 0.587 * g + 0.114 * b;
        let parts = if gray { [even; 3] } else { [r, g, b] };
        picture.put_pixel(x, y, Rgb(parts.map(|part| (part * fade) as u8)));
    }
    // Emojis and scripts the font lacks would be boxes.
    let shown: String = text.chars().filter(|c| c.is_whitespace() || font.glyph_id(*c).0 != 0).collect();
    if shown.trim().is_empty() {
        return Err("There is no text to quote".to_owned());
    }
    let mut size = 64.0;
    let mut lines = wrap(&font, size, shown.trim());
    while lines.len() as f32 * size * 1.2 > 400.0 && size > 14.0 {
        size -= 4.0;
        lines = wrap(&font, size, shown.trim());
    }
    lines.truncate((430.0 / (size * 1.2)) as usize);
    let mut y = (HEIGHT as f32 - lines.len() as f32 * size * 1.2 - 60.0) / 2.0 + size;
    for line in &lines {
        draw(&mut picture, &font, size, line, y, 255.0);
        y += size * 1.2;
    }
    draw(&mut picture, &font, 30.0, &format!("- {name}"), y + 30.0, 190.0);
    let mut out = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut out, image::ImageFormat::Png).map_err(|err| err.to_string())?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_a_quote() {
        let mut avatar = std::io::Cursor::new(Vec::new());
        RgbImage::from_fn(64, 64, |x, y| Rgb([x as u8 * 4, y as u8 * 4, 128])).write_to(&mut avatar, image::ImageFormat::Png).unwrap();
        let png = picture(avatar.get_ref(), "Phoenix is not a web page, so nothing here is CSS 🎉", "someone", false).unwrap();
        if let Ok(path) = std::env::var("QUOTE_OUT") {
            std::fs::write(path, &png).unwrap();
        }
        let drawn = image::load_from_memory(&png).unwrap().to_rgb8();
        assert_eq!(drawn.dimensions(), (WIDTH, HEIGHT));
        assert!(drawn.enumerate_pixels().any(|(x, _, pixel)| x > 600 && pixel.0[0] > 200));
        assert!(picture(avatar.get_ref(), &"long".repeat(500), "x", true).is_ok());
        assert!(picture(b"no", "x", "x", true).is_err());
    }
}
