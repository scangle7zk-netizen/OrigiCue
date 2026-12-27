//! Embedded pure-Rust 5x7 bitmap font and badge overlay renderer for contact sheets.
//! Zero external font dependencies; guarantees crisp `#1 00:05` timestamps on Windows.

use image::{Rgba, RgbaImage};

pub const GLYPH_WIDTH: u32 = 5;
pub const GLYPH_HEIGHT: u32 = 7;
pub const GLYPH_SPACING: u32 = 1;

/// Returns a 5x7 bitmap glyph (7 rows, bits 4..=0 from left to right).
pub fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        '#' => [
            0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010,
        ],
        ':' => [
            0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000,
        ],
        '.' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100,
        ],
        '-' => [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        '/' => [
            0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000,
        ],
        '+' => [
            0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
        ],
        ' ' => [0b00000; 7],
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        'D' => [
            0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
        'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
        'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        _ => [
            0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0b00000, 0b00100,
        ],
    }
}

/// Computes the rendered pixel `(width, height)` of `text` at integer `scale`.
pub fn measure_text(text: &str, scale: u32) -> (u32, u32) {
    let scale = scale.max(1);
    let char_count = text.chars().count() as u32;
    if char_count == 0 {
        return (0, GLYPH_HEIGHT * scale);
    }
    let width = (char_count * GLYPH_WIDTH + (char_count - 1) * GLYPH_SPACING) * scale;
    let height = GLYPH_HEIGHT * scale;
    (width, height)
}

/// Alpha-blends a source RGBA pixel onto an existing destination RGBA pixel.
#[inline]
pub fn blend_pixel(dst: Rgba<u8>, src: Rgba<u8>) -> Rgba<u8> {
    let sa = u32::from(src[3]);
    if sa == 0 {
        return dst;
    }
    if sa == 255 {
        return src;
    }
    let inv_sa = 255 - sa;
    let r = (u32::from(src[0]) * sa + u32::from(dst[0]) * inv_sa) / 255;
    let g = (u32::from(src[1]) * sa + u32::from(dst[1]) * inv_sa) / 255;
    let b = (u32::from(src[2]) * sa + u32::from(dst[2]) * inv_sa) / 255;
    let a = sa + (u32::from(dst[3]) * inv_sa) / 255;
    Rgba([r as u8, g as u8, b as u8, a.min(255) as u8])
}

/// Fills a rectangle on `img` with alpha blending, clamped to canvas bounds.
pub fn fill_rect_alpha(
    img: &mut RgbaImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    color: Rgba<u8>,
) {
    let max_x = x.saturating_add(width).min(img.width());
    let max_y = y.saturating_add(height).min(img.height());
    for py in y..max_y {
        for px in x..max_x {
            let dst = *img.get_pixel(px, py);
            img.put_pixel(px, py, blend_pixel(dst, color));
        }
    }
}

/// Draws a 1px outline rectangle with alpha blending, clamped to canvas bounds.
pub fn stroke_rect_alpha(
    img: &mut RgbaImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    color: Rgba<u8>,
) {
    if width == 0 || height == 0 {
        return;
    }
    fill_rect_alpha(img, x, y, width, 1, color);
    if height > 1 {
        fill_rect_alpha(img, x, y.saturating_add(height - 1), width, 1, color);
    }
    if height > 2 {
        fill_rect_alpha(img, x, y.saturating_add(1), 1, height - 2, color);
        if width > 1 {
            fill_rect_alpha(
                img,
                x.saturating_add(width - 1),
                y.saturating_add(1),
                1,
                height - 2,
                color,
            );
        }
    }
}

/// Draws bitmap text at `(x, y)` with integer `scale` and RGBA color.
pub fn draw_text(img: &mut RgbaImage, x: u32, y: u32, text: &str, scale: u32, color: Rgba<u8>) {
    let scale = scale.max(1);
    let img_w = img.width();
    let img_h = img.height();
    let advance = (GLYPH_WIDTH + GLYPH_SPACING) * scale;

    for (idx, ch) in text.chars().enumerate() {
        let glyph = glyph_5x7(ch);
        let gx = x.saturating_add((idx as u32).saturating_mul(advance));
        for (row_idx, &row_bits) in glyph.iter().enumerate() {
            for col_idx in 0..GLYPH_WIDTH {
                let mask = 1u8 << (GLYPH_WIDTH - 1 - col_idx);
                if (row_bits & mask) == 0 {
                    continue;
                }
                let base_px = gx.saturating_add(col_idx * scale);
                let base_py = y.saturating_add((row_idx as u32) * scale);
                for dy in 0..scale {
                    let py = base_py.saturating_add(dy);
                    if py >= img_h {
                        continue;
                    }
                    for dx in 0..scale {
                        let px = base_px.saturating_add(dx);
                        if px >= img_w {
                            continue;
                        }
                        let dst = *img.get_pixel(px, py);
                        img.put_pixel(px, py, blend_pixel(dst, color));
                    }
                }
            }
        }
    }
}

/// Draws a high-contrast semi-transparent dark badge with crisp white bitmap text and subtle drop shadow.
pub fn draw_badge(img: &mut RgbaImage, x: u32, y: u32, text: &str, scale: u32) {
    let scale = scale.max(1);
    let (text_w, text_h) = measure_text(text, scale);
    let pad_x = 6 * scale.min(2);
    let pad_y = 4 * scale.min(2);
    let badge_w = text_w.saturating_add(pad_x * 2);
    let badge_h = text_h.saturating_add(pad_y * 2);

    // Semi-transparent dark pill background + subtle light border
    fill_rect_alpha(img, x, y, badge_w, badge_h, Rgba([10, 12, 16, 208]));
    stroke_rect_alpha(img, x, y, badge_w, badge_h, Rgba([255, 255, 255, 56]));

    let tx = x.saturating_add(pad_x);
    let ty = y.saturating_add(pad_y);
    // 1px dark drop shadow for readability
    draw_text(
        img,
        tx.saturating_add(1),
        ty.saturating_add(1),
        text,
        scale,
        Rgba([0, 0, 0, 190]),
    );
    // Crisp white foreground
    draw_text(img, tx, ty, text, scale, Rgba([248, 250, 252, 255]));
}
