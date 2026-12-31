//! System prompts, JSON schema builder, clipboard bridge prompt assembler,
//! and resilient structured output parser for reverse prompting.
//! Owned by `rust-providers`.

pub mod board_ai;
pub mod clipboard;
pub mod organize;
pub mod schema;
pub mod templates;

use crate::error::AppResult;
use crate::models::{MediaKind, ReverseResult, ReverseStructuredTags, ReverseTargetPresets, StyleBias};

pub use board_ai::{
    board_map_example_json, board_map_output_json_schema, board_schema_example_json,
    board_schema_output_json_schema, build_board_map_system_instruction,
    build_board_map_user_prompt, build_board_schema_system_instruction,
    build_board_schema_user_prompt, build_clipboard_board_ai_instructions,
    build_clipboard_board_map_prompt, build_clipboard_board_schema_prompt,
};
pub use clipboard::{build_clipboard_bridge_instructions, build_clipboard_bridge_prompt};
pub use organize::{
    build_clipboard_organize_instructions, build_clipboard_organize_prompt,
    build_organize_system_instruction, build_organize_user_prompt, organize_output_json_schema,
    organize_output_schema_example_json,
};
pub use schema::{reverse_output_json_schema, reverse_output_schema_example_json};
pub use templates::{
    build_refine_system_instruction, build_refine_user_prompt, build_system_instruction_with_schema,
    build_user_prompt_detailed, style_bias_profile, StyleBiasProfile,
};

/// Parsed core fields produced by any reverse provider (before attaching media & provider metadata).
#[derive(Debug, Clone)]
pub struct ParsedReverseOutput {
    pub title: String,
    pub target_model: String,
    pub prompt_en: String,
    pub prompt_zh: String,
    pub negative_prompt: String,
    pub structured_tags: ReverseStructuredTags,
    pub target_presets: ReverseTargetPresets,
    pub tags: Vec<String>,
}

/// Builds the canonical OrigiCue multimodal reverse system instruction.
pub fn build_system_instruction(media_kind: MediaKind, style_bias: StyleBias) -> String {
    templates::build_system_instruction(media_kind, style_bias)
}

/// Builds the user instruction message including dimensions, duration, keyframe notes, and user hints.
pub fn build_user_prompt(
    media_kind: MediaKind,
    style_bias: StyleBias,
    notes: Option<&str>,
    width: Option<u32>,
    height: Option<u32>,
    duration_sec: Option<f64>,
    keyframe_count: usize,
) -> String {
    templates::build_user_prompt(
        media_kind,
        style_bias,
        notes,
        width,
        height,
        duration_sec,
        keyframe_count,
    )
}

/// Convenience wrapper for building a refinement prompt pair `(system_instruction, user_prompt)`.
pub fn build_refine_prompts(
    previous: &ReverseResult,
    instruction: &str,
    include_schema_example: bool,
) -> (String, String) {
    (
        templates::build_refine_system_instruction(
            previous.modality,
            previous.style_bias,
            include_schema_example,
        ),
        templates::build_refine_user_prompt(previous, instruction),
    )
}

/// Parses raw LLM JSON (or fenced JSON / semi-structured text with trailing commas)
/// into `ParsedReverseOutput`. Delegates to `crate::providers::parser::parse_reverse_output`.
pub fn parse_reverse_output(raw_text: &str) -> AppResult<ParsedReverseOutput> {
    crate::providers::parser::parse_reverse_output(raw_text)
}
