//! Pure-Rust video keyframe contact sheet generator using the `image` crate.
//! Arranges 1–9 extracted frames into a neat grid (e.g. 2x2, 3x2, 3x3) with
//! semi-transparent index (`#1`, `#2`, ...) + timestamp (`mm:ss`) badges and
//! writes PNG safely with `create_new(true)` (never overwrites existing files).

use std::fs::OpenOptions;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};
use image::{DynamicImage, GenericImageView, ImageFormat, ImageReader, Rgba, RgbaImage};

use crate::error::{AppError, AppResult};
use crate::media::font5x7::{draw_badge, stroke_rect_alpha};

const CANVAS_BG: Rgba<u8> = Rgba([12, 14, 18, 255]);
const CELL_BG: Rgba<u8> = Rgba([18, 20, 26, 255]);
const CELL_BORDER: Rgba<u8> = Rgba([52, 60, 74, 255]);

const OUTER_PADDING: u32 = 16;
const CELL_GAP: u32 = 10;
const TARGET_CELL_WIDTH: u32 = 480;
const MIN_CELL_HEIGHT: u32 = 200;
const MAX_CELL_HEIGHT: u32 = 540;
const DEFAULT_CELL_HEIGHT: u32 = 270; // 16:9 for 480px width
const BADGE_INSET: u32 = 10;
const BADGE_FONT_SCALE: u32 = 2;

/// Input descriptor for one tile in a generated contact sheet.
#[derive(Debug, Clone)]
pub struct ContactSheetFrame {
    /// 1-based display index (`#1`, `#2`, ...).
    pub index: u32,
    /// Frame timestamp in seconds.
    pub timestamp_sec: f64,
    /// Path to the decoded keyframe image on disk.
    pub image_path: PathBuf,
}

/// Formats seconds into `mm:ss` (clamping invalid/negative values to `00:00`).
pub fn format_timestamp_mmss(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "00:00".to_string();
    }
    let total_secs = seconds.floor() as u64;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

/// Chooses neat `(cols, rows)` grid dimensions for `frame_count` frames.
pub fn choose_grid_dimensions(frame_count: usize) -> (u32, u32) {
    match frame_count {
        0 | 1 => (1, 1),
        2 => (2, 1),
        3 => (3, 1),
        4 => (2, 2),
        5 | 6 => (3, 2),
        7..=9 => (3, 3),
        n => {
            let cols = 3u32;
            let rows = (n as u32).div_ceil(cols);
            (cols, rows)
        }
    }
}

/// Renders a PNG contact sheet from `frames` and writes it to `output_path` using `create_new(true)`.
/// Returns the output image `(width, height)`.
pub fn render_contact_sheet(
    frames: &[ContactSheetFrame],
    output_path: &Path,
) -> AppResult<(u32, u32)> {
    if frames.is_empty() {
        return Err(AppError::media_failed(
            "无法生成关键帧拼图：没有可用的关键帧图像。",
        ));
    }

    let mut decoded_frames: Vec<(&ContactSheetFrame, DynamicImage)> =
        Vec::with_capacity(frames.len());
    for frame in frames {
        let reader = ImageReader::open(&frame.image_path)
            .map_err(|err| {
                AppError::media_failed("读取关键帧图像失败，无法生成拼图。")
                    .with_details(err.to_string())
            })?
            .with_guessed_format()
            .map_err(|err| {
                AppError::media_failed("识别关键帧图像格式失败，无法生成拼图。")
                    .with_details(err.to_string())
            })?;
        let img = reader.decode().map_err(|err| {
            AppError::media_failed("解码关键帧图像失败，无法生成拼图。")
                .with_details(err.to_string())
        })?;
        decoded_frames.push((frame, img));
    }

    let cell_w = TARGET_CELL_WIDTH;
    let cell_h = infer_cell_height(&decoded_frames[0].1, cell_w);
    let (cols, rows) = choose_grid_dimensions(decoded_frames.len());

    let canvas_w = OUTER_PADDING * 2 + cols * cell_w + cols.saturating_sub(1) * CELL_GAP;
    let canvas_h = OUTER_PADDING * 2 + rows * cell_h + rows.saturating_sub(1) * CELL_GAP;

    let mut canvas = RgbaImage::from_pixel(canvas_w, canvas_h, CANVAS_BG);

    for (slot_idx, (meta, img)) in decoded_frames.iter().enumerate() {
        let col = (slot_idx as u32) % cols;
        let row = (slot_idx as u32) / cols;
        let cell_x = OUTER_PADDING + col * (cell_w + CELL_GAP);
        let cell_y = OUTER_PADDING + row * (cell_h + CELL_GAP);

        // Fill cell background
        for py in cell_y..(cell_y + cell_h) {
            for px in cell_x..(cell_x + cell_w) {
                canvas.put_pixel(px, py, CELL_BG);
            }
        }

        // Fit image inside cell preserving aspect ratio (letterbox/pillarbox centered)
        let fitted = img.resize(cell_w, cell_h, FilterType::Triangle).to_rgba8();
        let offset_x = cell_x + (cell_w.saturating_sub(fitted.width())) / 2;
        let offset_y = cell_y + (cell_h.saturating_sub(fitted.height())) / 2;
        imageops::overlay(&mut canvas, &fitted, i64::from(offset_x), i64::from(offset_y));

        // Draw subtle cell border
        stroke_rect_alpha(&mut canvas, cell_x, cell_y, cell_w, cell_h, CELL_BORDER);

        // Draw top-left `#N mm:ss` badge
        let badge_label = format!("#{} {}", meta.index, format_timestamp_mmss(meta.timestamp_sec));
        draw_badge(
            &mut canvas,
            cell_x + BADGE_INSET,
            cell_y + BADGE_INSET,
            &badge_label,
            BADGE_FONT_SCALE,
        );
    }

    let mut png_buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(canvas)
        .write_to(&mut png_buf, ImageFormat::Png)
        .map_err(|err| {
            AppError::media_failed("编码关键帧拼图 PNG 失败。").with_details(err.to_string())
        })?;

    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Strict no-overwrite policy via `create_new(true)`
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output_path)
        .map_err(|err| {
            AppError::storage("写入关键帧拼图失败（目标文件已存在或目录不可写）。")
                .with_details(err.to_string())
        })?;
    file.write_all(&png_buf.into_inner())?;
    file.flush()?;

    Ok((canvas_w, canvas_h))
}

fn infer_cell_height(first_image: &DynamicImage, cell_width: u32) -> u32 {
    let (src_w, src_h) = first_image.dimensions();
    if src_w == 0 || src_h == 0 {
        return DEFAULT_CELL_HEIGHT;
    }
    let ratio = f64::from(src_h) / f64::from(src_w);
    let raw_h = (f64::from(cell_width) * ratio).round() as u32;
    // Keep even dimensions and sensible vertical bounds
    let clamped = raw_h.clamp(MIN_CELL_HEIGHT, MAX_CELL_HEIGHT);
    clamped & !1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_timestamps_as_mmss() {
        assert_eq!(format_timestamp_mmss(0.0), "00:00");
        assert_eq!(format_timestamp_mmss(-3.5), "00:00");
        assert_eq!(format_timestamp_mmss(f64::NAN), "00:00");
        assert_eq!(format_timestamp_mmss(5.9), "00:05");
        assert_eq!(format_timestamp_mmss(65.2), "01:05");
        assert_eq!(format_timestamp_mmss(180.0), "03:00");
    }

    #[test]
    fn chooses_expected_grid_dimensions() {
        assert_eq!(choose_grid_dimensions(1), (1, 1));
        assert_eq!(choose_grid_dimensions(2), (2, 1));
        assert_eq!(choose_grid_dimensions(4), (2, 2));
        assert_eq!(choose_grid_dimensions(5), (3, 2));
        assert_eq!(choose_grid_dimensions(6), (3, 2));
        assert_eq!(choose_grid_dimensions(7), (3, 3));
        assert_eq!(choose_grid_dimensions(9), (3, 3));
    }

    #[test]
    fn renders_contact_sheet_png_without_overwriting() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut frames = Vec::new();
        for idx in 1..=4u32 {
            let p = dir.path().join(format!("f{idx}.png"));
            let img = RgbaImage::from_pixel(320, 180, Rgba([idx as u8 * 50, 80, 160, 255]));
            DynamicImage::ImageRgba8(img)
                .save_with_format(&p, ImageFormat::Png)
                .expect("save frame");
            frames.push(ContactSheetFrame {
                index: idx,
                timestamp_sec: f64::from(idx) * 3.0,
                image_path: p,
            });
        }

        let out = dir.path().join("contact_sheet.png");
        let (w, h) = render_contact_sheet(&frames, &out).expect("render contact sheet");
        assert!(w >= 960);
        assert!(h >= 400);
        assert!(out.exists());

        // Second write to same path must fail (create_new)
        let second = render_contact_sheet(&frames, &out);
        assert!(second.is_err());
    }
}
