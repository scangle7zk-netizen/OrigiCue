//! Integration tests for media format magic-byte validation, ffprobe/showinfo parsing,
//! keyframe sampling (4–9 frames), grid calculation, pure-Rust contact sheet rendering,
//! and FFmpeg unavailable graceful degradation.

use image::{DynamicImage, GenericImageView, ImageFormat, ImageReader, Rgba, RgbaImage};

use origicue_desktop_lib::db;
use origicue_desktop_lib::error::ErrorCode;
use origicue_desktop_lib::media::ffmpeg::{parse_ffmpeg_version_output, parse_ffprobe_json};
use origicue_desktop_lib::media::{
    choose_grid_dimensions, detect_media_format, encode_rgba_to_png, ffmpeg_install_guidance,
    format_timestamp_mmss, import_media_file_internal, inspect_media_internal,
    parse_showinfo_pts_times, preprocess_video_internal, probe_ffmpeg_status, render_contact_sheet,
    select_keyframe_timestamps, validate_import_source_path, ContactSheetFrame,
};
use origicue_desktop_lib::models::{ImportMediaFilePayload, MediaKind, PreprocessVideoPayload};
use origicue_desktop_lib::state::AppState;
use origicue_desktop_lib::storage;

#[test]
fn magic_byte_detection_accepts_valid_formats_and_blocks_spoofed_extensions() {
    let png = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
    let jpg = [0xFF, 0xD8, 0xFF, 0xE1, 0, 0, 0, 0];
    let webp = b"RIFF\x24\x00\x00\x00WEBP";
    let mp4 = b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00";
    let mov = b"\x00\x00\x00\x14ftypqt  \x00\x00\x00\x00";
    let webm = [0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42, 0x86, 0x81];

    assert_eq!(
        detect_media_format(&png, Some("png")).expect("png").kind,
        MediaKind::Image
    );
    assert_eq!(
        detect_media_format(&jpg, Some("jpeg")).expect("jpg").mime,
        "image/jpeg"
    );
    assert_eq!(
        detect_media_format(webp, Some("webp")).expect("webp").ext,
        "webp"
    );
    assert_eq!(
        detect_media_format(mp4, Some("mp4")).expect("mp4").kind,
        MediaKind::Video
    );
    assert_eq!(
        detect_media_format(mov, Some("mov")).expect("mov").mime,
        "video/quicktime"
    );
    assert_eq!(
        detect_media_format(&webm, Some("webm")).expect("webm").ext,
        "webm"
    );

    // Cross-type extension tampering must be rejected
    assert_eq!(
        detect_media_format(&png, Some("mp4"))
            .expect_err("PNG disguised as MP4")
            .code,
        ErrorCode::ValidationError
    );
    assert_eq!(
        detect_media_format(mp4, Some("png"))
            .expect_err("MP4 disguised as PNG")
            .code,
        ErrorCode::ValidationError
    );

    // HEIC / AVIF disguised as MP4 must be rejected
    let heic = b"\x00\x00\x00\x18ftypheic\x00\x00\x00\x00";
    let avif = b"\x00\x00\x00\x18ftypavif\x00\x00\x00\x00";
    assert!(detect_media_format(heic, Some("mp4")).is_err());
    assert!(detect_media_format(avif, Some("mp4")).is_err());

    // Unsupported binary & extension
    assert!(detect_media_format(b"MZ\x90\x00\x03\x00", Some("exe")).is_err());
    assert!(detect_media_format(b"plain text file", Some("txt")).is_err());
}

#[test]
fn parses_ffprobe_json_with_rotation_and_ffmpeg_version_and_showinfo() {
    let ver_stdout = "ffmpeg version 7.1-essentials_build-www.gyan.dev Copyright (c) 2000-2024\nbuilt with gcc";
    assert_eq!(
        parse_ffmpeg_version_output(ver_stdout).as_deref(),
        Some("7.1-essentials_build-www.gyan.dev")
    );
    assert!(parse_ffmpeg_version_output("not ffmpeg output").is_none());

    let ffprobe_rotated = r#"{
        "format": { "duration": "42.750000" },
        "streams": [
            {
                "codec_type": "video",
                "codec_name": "hevc",
                "width": 1920,
                "height": 1080,
                "avg_frame_rate": "60000/1001",
                "tags": { "rotate": "90" }
            },
            {
                "codec_type": "audio",
                "codec_name": "aac"
            }
        ]
    }"#;
    let meta = parse_ffprobe_json(ffprobe_rotated).expect("ffprobe json");
    // 90-degree rotation swaps width and height
    assert_eq!(meta.width, Some(1080));
    assert_eq!(meta.height, Some(1920));
    assert_eq!(meta.codec_name.as_deref(), Some("hevc"));
    assert_eq!(meta.fps, Some(59.94));
    assert!(meta.has_audio);
    assert!((meta.duration_sec.unwrap() - 42.75).abs() < 0.001);

    assert_eq!(
        parse_ffprobe_json("{broken").expect_err("invalid ffprobe").code,
        ErrorCode::MediaProcessingFailed
    );

    let showinfo_stderr = r#"
[Parsed_showinfo_1 @ 000001] n:   0 pts:  15000 pts_time:0.500   pos:  2048
[Parsed_showinfo_1 @ 000001] n:   1 pts:  90000 pts_time:3.25    pos: 10240
[Parsed_showinfo_1 @ 000001] n:   2 pts: 240000 pts_time: 12.800 pos: 98304
frame=  120 fps=0.0 q=-0.0 size=N/A time=00:00:15.00
"#;
    let pts = parse_showinfo_pts_times(showinfo_stderr);
    assert_eq!(pts, vec![0.5, 3.25, 12.8]);
}

#[test]
fn keyframe_sampling_enforces_4_to_9_range_with_backfill_and_downsampling() {
    // 1. Static shot (0 detected cuts) -> uniformly backfills to target (6)
    let static_kf = select_keyframe_timestamps(&[], Some(36.0), 6);
    assert_eq!(static_kf.len(), 6);
    assert!(static_kf.windows(2).all(|w| w[0] < w[1]));

    // 2. Few cuts (2 < 4) -> preserves cuts and backfills to target (4 when target < 4 clamped)
    let sparse_kf = select_keyframe_timestamps(&[5.0, 20.0], Some(30.0), 2);
    assert_eq!(sparse_kf.len(), 4);
    assert!(sparse_kf.contains(&5.0));
    assert!(sparse_kf.contains(&20.0));
    assert!(sparse_kf.windows(2).all(|w| w[0] < w[1]));

    // 3. Moderate cuts (5 within 4..=6) -> preserves all 5
    let moderate_scenes = vec![2.0, 9.0, 16.0, 23.0, 28.0];
    let moderate_kf = select_keyframe_timestamps(&moderate_scenes, Some(30.0), 6);
    assert_eq!(moderate_kf, moderate_scenes);

    // 4. Rapid cuts (24 scenes) with target > 9 -> clamped & uniformly downsampled to 9
    let rapid_scenes: Vec<f64> = (1..=24).map(|i| f64::from(i) * 2.0).collect();
    let downsampled = select_keyframe_timestamps(&rapid_scenes, Some(60.0), 15);
    assert_eq!(downsampled.len(), 9);
    assert!(downsampled.windows(2).all(|w| w[0] < w[1]));

    // 5. Ultra-short clip
    assert_eq!(select_keyframe_timestamps(&[], Some(0.1), 6), vec![0.0]);
}

#[test]
fn grid_dimensions_and_timestamp_formatting_match_spec() {
    assert_eq!(choose_grid_dimensions(1), (1, 1));
    assert_eq!(choose_grid_dimensions(2), (2, 1));
    assert_eq!(choose_grid_dimensions(3), (3, 1));
    assert_eq!(choose_grid_dimensions(4), (2, 2));
    assert_eq!(choose_grid_dimensions(5), (3, 2));
    assert_eq!(choose_grid_dimensions(6), (3, 2));
    assert_eq!(choose_grid_dimensions(7), (3, 3));
    assert_eq!(choose_grid_dimensions(8), (3, 3));
    assert_eq!(choose_grid_dimensions(9), (3, 3));

    assert_eq!(format_timestamp_mmss(0.0), "00:00");
    assert_eq!(format_timestamp_mmss(-10.0), "00:00");
    assert_eq!(format_timestamp_mmss(f64::NAN), "00:00");
    assert_eq!(format_timestamp_mmss(9.8), "00:09");
    assert_eq!(format_timestamp_mmss(75.4), "01:15");
    assert_eq!(format_timestamp_mmss(180.0), "03:00");
}

#[test]
fn pure_rust_contact_sheet_renders_valid_png_and_refuses_overwrite() {
    let dir = tempfile::tempdir().expect("tempdir");

    let mut frames = Vec::new();
    for idx in 1..=6u32 {
        let frame_path = dir.path().join(format!("kf_{idx:02}.png"));
        let img = RgbaImage::from_pixel(
            640,
            360,
            Rgba([(idx * 35) as u8, (220 - idx * 25) as u8, 140, 255]),
        );
        DynamicImage::ImageRgba8(img)
            .save_with_format(&frame_path, ImageFormat::Png)
            .expect("save frame png");
        frames.push(ContactSheetFrame {
            index: idx,
            timestamp_sec: f64::from(idx) * 4.5,
            image_path: frame_path,
        });
    }

    let output_path = dir.path().join("sheet").join("contact_sheet.png");
    let (w, h) = render_contact_sheet(&frames, &output_path).expect("render contact sheet");

    // 6 frames -> 3x2 grid; each cell is 480x270 (16:9), padding 16, gap 10
    assert_eq!(w, 16 * 2 + 3 * 480 + 2 * 10);
    assert_eq!(h, 16 * 2 + 2 * 270 + 10);
    assert!(output_path.is_file());

    // Decode rendered PNG to confirm integrity
    let decoded = ImageReader::open(&output_path)
        .expect("open sheet")
        .with_guessed_format()
        .expect("guess format")
        .decode()
        .expect("decode png");
    assert_eq!(decoded.dimensions(), (w, h));

    // Non-overwrite guard via OpenOptions::create_new(true)
    let overwrite_err = render_contact_sheet(&frames, &output_path)
        .expect_err("rendering to existing contact sheet path must fail");
    assert_eq!(overwrite_err.code, ErrorCode::StorageError);

    // Empty frames slice fails cleanly
    let empty_err = render_contact_sheet(&[], &dir.path().join("empty.png"))
        .expect_err("empty frames must fail");
    assert_eq!(empty_err.code, ErrorCode::MediaProcessingFailed);
}

#[tokio::test]
async fn image_import_and_ffmpeg_missing_guidance_never_panic() {
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState");
    state.with_db(db::init_database).expect("init_database");

    // Reject unsafe import source paths (parent traversal, NUL byte, Windows device prefix)
    assert!(validate_import_source_path("").is_err());
    assert!(validate_import_source_path("..\\secret.png").is_err());
    assert!(validate_import_source_path("bad\0path.png").is_err());
    assert!(validate_import_source_path(r"\\.\PhysicalDrive0").is_err());

    // Encode RGBA to PNG and import from external temp file
    let rgba = [255u8, 128, 64, 255].repeat(4 * 4);
    let png_bytes = encode_rgba_to_png(4, 4, &rgba).expect("encode rgba");
    let src_dir = tempfile::tempdir().expect("src dir");
    let src_png = src_dir.path().join("input_art.png");
    std::fs::write(&src_png, &png_bytes).expect("write src png");

    let imported = import_media_file_internal(
        &state,
        &ImportMediaFilePayload {
            source_path: src_png.to_string_lossy().to_string(),
        },
    )
    .await
    .expect("import image");
    assert_eq!(imported.media_kind, MediaKind::Image);
    assert_eq!(imported.width, Some(4));
    assert_eq!(imported.height, Some(4));
    assert!(imported.relative_path.starts_with("media/"));

    let inspected =
        inspect_media_internal(&state, &imported.relative_path).expect("inspect imported image");
    assert_eq!(inspected.width, Some(4));
    assert_eq!(inspected.height, Some(4));

    // Guidance string always contains actionable Chinese & winget instructions
    let guidance = ffmpeg_install_guidance();
    assert!(guidance.contains("winget install Gyan.FFmpeg"));
    assert!(guidance.contains("图片反推功能不受任何影响"));

    // Probing a nonexistent custom FFmpeg path must never panic
    let probe = probe_ffmpeg_status(Some(r"Z:\nonexistent_origicue_dir\ffmpeg.exe"), true);
    if !probe.available {
        // When FFmpeg is unavailable on the host, preprocess_video_internal must gracefully degrade
        let fake_mp4 = b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00\x00\x00\x00\x00";
        let (vid_rel, _) = storage::save_bytes_to_media(&state, fake_mp4, "mp4").expect("save mp4");
        let degraded = preprocess_video_internal(
            None,
            &state,
            &PreprocessVideoPayload {
                request_id: Some("req-degraded".to_string()),
                media_path: vid_rel,
                max_keyframes: Some(6),
                generate_contact_sheet: Some(true),
            },
        )
        .await
        .expect("degraded preprocess must return Ok without crashing");
        assert!(!degraded.ffmpeg_used);
        assert!(degraded.keyframes.is_empty());
        assert!(degraded
            .notice
            .as_deref()
            .unwrap_or("")
            .contains("winget install Gyan.FFmpeg"));
    }
}
