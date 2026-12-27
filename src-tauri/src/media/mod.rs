//! FFmpeg/ffprobe discovery, media inspection, video keyframe extraction, and pure-Rust contact sheet stitching.
//! Owned by `rust-media`.

pub mod contact_sheet;
pub mod ffmpeg;
pub mod font5x7;
pub mod inspect;
pub mod pipeline;

pub use contact_sheet::{
    ContactSheetFrame, choose_grid_dimensions, format_timestamp_mmss, render_contact_sheet,
};
pub use ffmpeg::{
    FFMPEG_INSTALL_GUIDANCE, VideoProbeMetadata, build_command, build_tokio_command,
    probe_ffmpeg_status, probe_video_metadata, probe_video_metadata_async,
};
pub use inspect::{
    DetectedMediaFormat, detect_media_format, encode_rgba_to_png, import_image_bytes_internal,
    import_media_file_internal, import_rgba_image_internal, inspect_media_internal,
    validate_import_source_path,
};
pub use pipeline::{
    parse_showinfo_pts_times, preprocess_video_internal, preprocess_video_with_cancel,
    select_keyframe_timestamps,
};

/// Returns clear Chinese installation guidance when FFmpeg/FFprobe is unavailable.
pub fn ffmpeg_install_guidance() -> &'static str {
    FFMPEG_INSTALL_GUIDANCE
}
