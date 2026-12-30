//! Pure-Rust STEP (`.step` / `.stp`) import aligned with
//! `OrcaSlicer/src/libslic3r/Format/STEP.{hpp,cpp}` (`Step::load`, `Step::mesh`,
//! `getNamedSolids`, `Model::read_from_step`).

use std::io::Cursor;

use cadmpeg_codec_step::StepCodec;
use cadmpeg_core::decode::DecodeDepth;
use cadmpeg_ir::{
    CadIr,
    codec::{Codec, DecodeOptions},
};

use crate::{
    InputFormat, Model, Project, SliceError,
    cad::{self, CadImportOptions, NamedMesh},
};

/// Alias for [`CadImportOptions`] for STEP-specific callers (`STEP.hpp:57-61`).
pub type StepImportOptions = CadImportOptions;

pub(crate) fn looks_like_step(input: &[u8]) -> bool {
    strip_utf8_bom(input)
        .trim_ascii_start()
        .starts_with(b"ISO-10303-21;")
}

pub fn load_step_project(
    input: &[u8],
    filename: &str,
    options: CadImportOptions,
) -> Result<Project, SliceError> {
    let meshes = decode_and_tessellate(input, options)?;
    cad::named_meshes_to_project(filename, meshes)
}

pub fn load_step_model(input: &[u8], options: CadImportOptions) -> Result<Model, SliceError> {
    let meshes = decode_and_tessellate(input, options)?;
    Ok(cad::named_meshes_to_model(InputFormat::Step, meshes))
}

/// Facet-count preview matching `Step::get_triangle_num` (`STEP.cpp:884-912`).
pub fn step_triangle_count(input: &[u8], options: CadImportOptions) -> Result<usize, SliceError> {
    options.validate()?;
    let input_is_utf8 = std::str::from_utf8(strip_utf8_bom(input)).is_ok();
    let ir = decode_step_ir(input)?;
    cad::count_ir_triangles(&ir, options, |raw| normalize_step_name(raw, input_is_utf8))
}

pub(crate) fn load_step_meshes(
    input: &[u8],
    options: CadImportOptions,
) -> Result<Vec<NamedMesh>, SliceError> {
    decode_and_tessellate(input, options)
}

fn decode_and_tessellate(
    input: &[u8],
    options: CadImportOptions,
) -> Result<Vec<NamedMesh>, SliceError> {
    options.validate()?;
    let input_is_utf8 = std::str::from_utf8(strip_utf8_bom(input)).is_ok();
    let ir = decode_step_ir(input)?;
    cad::ir_to_named_meshes(&ir, options, |raw| normalize_step_name(raw, input_is_utf8))
}

fn decode_step_ir(input: &[u8]) -> Result<CadIr, SliceError> {
    if input.is_empty() {
        return Err(SliceError::EmptyInput);
    }
    let clean = strip_utf8_bom(input).trim_ascii_start();
    if !clean.starts_with(b"ISO-10303-21;") {
        return Err(SliceError::InvalidInput(
            "Loading of a model file failed: missing ISO-10303-21 header".to_owned(),
        ));
    }
    let codec = StepCodec::default();
    let opts = DecodeOptions {
        depth: DecodeDepth::Geometry,
        ..DecodeOptions::default()
    };
    let decoded = codec
        .decode(&mut Cursor::new(clean), &opts)
        .map_err(|err| SliceError::InvalidInput(format!("STEP decode failed: {err}")))?;
    Ok(decoded.into_parts().0)
}

fn strip_utf8_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)
}

/// Recovers raw UTF-8 bytes that strict ISO-10303-21 decoded as ISO-8859-1
/// (`OrcaSlicer/tests/libslic3r/test_step.cpp:42-55`), preserves decoded
/// ISO-10303-21 Latin-1 escapes (`\X\`, `\X2\`) on valid UTF-8 STEP inputs
/// (`STEP.cpp:218,490`), and rejects raw non-UTF-8 byte sequences so callers
/// fall back to sequential `"1"`, `"2"`, ...
fn normalize_step_name(raw: &str, input_is_utf8: bool) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    if raw.is_ascii() {
        return Some(raw.to_owned());
    }
    let all_latin1 = raw.chars().all(|c| (c as u32) <= 0xFF);
    if !all_latin1 {
        // Already decoded via `\X2\...\X0\` Unicode escape.
        return Some(raw.to_owned());
    }
    let bytes: Vec<u8> = raw.chars().map(|c| c as u8).collect();
    if let Ok(recovered) = std::str::from_utf8(&bytes) {
        return Some(recovered.to_owned());
    }
    input_is_utf8.then(|| raw.to_owned())
}
