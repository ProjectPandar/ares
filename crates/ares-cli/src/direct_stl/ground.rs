use std::path::Path;

use ares_core::{CliSavedProjectTransform, GroundFace, ImportedStl, SliceError};
use clap::ArgMatches;

use crate::{args::DirectSliceArgs, diagnostics::DiagnosticLog, failure::CliFailure};

#[derive(clap::Args)]
pub(crate) struct DirectGroundArgs {
    /// Lay each direct STL object on the largest eligible convex-hull face.
    #[arg(long, value_parser = crate::args::parse_cli_bool)]
    ground_largest_face: Option<bool>,
    /// Lay each direct STL object on the face closest to an object-space normal.
    #[arg(long, value_name = "NX,NY,NZ")]
    ground_face_normal: Option<String>,
    /// Lay each direct STL object on the face containing an object-space point.
    #[arg(long, value_name = "X,Y,Z")]
    ground_face_point: Option<String>,
}

impl DirectGroundArgs {
    pub(crate) fn requested(&self) -> bool {
        self.ground_largest_face == Some(true)
            || self.ground_face_normal.is_some()
            || self.ground_face_point.is_some()
    }

    pub(crate) fn any_specified(&self) -> bool {
        self.ground_largest_face.is_some()
            || self.ground_face_normal.is_some()
            || self.ground_face_point.is_some()
    }

    pub(crate) fn ground_present_flags(&self) -> Vec<&'static str> {
        let mut flags = Vec::new();
        if self.ground_largest_face.is_some() {
            flags.push("ground-largest-face");
        }
        if self.ground_face_normal.is_some() {
            flags.push("ground-face-normal");
        }
        if self.ground_face_point.is_some() {
            flags.push("ground-face-point");
        }
        flags
    }

    pub(crate) fn saved_entries(
        &self,
        matches: &ArgMatches,
    ) -> Vec<(usize, Result<GroundFace, String>)> {
        let mut entries = Vec::new();
        if self.ground_largest_face == Some(true)
            && let Some(position) = matches.index_of("ground_largest_face")
        {
            entries.push((position, Ok(GroundFace::Largest)));
        }
        if let Some(value) = self.ground_face_normal.as_deref()
            && let Some(position) = matches.index_of("ground_face_normal")
        {
            entries.push((
                position,
                parse_ground_values("ground_face_normal", value).map(GroundFace::Normal),
            ));
        }
        if let Some(value) = self.ground_face_point.as_deref()
            && let Some(position) = matches.index_of("ground_face_point")
        {
            entries.push((
                position,
                parse_ground_values("ground_face_point", value).map(GroundFace::Point),
            ));
        }
        entries.sort_unstable_by_key(|(position, _)| *position);
        entries
    }

    pub(crate) fn selection(
        &self,
        output: &Path,
        diagnostics: &mut DiagnosticLog,
    ) -> Result<Option<GroundFace>, CliFailure> {
        if self.ground_largest_face == Some(true) {
            return Ok(Some(GroundFace::Largest));
        }
        if let Some(value) = self.ground_face_normal.as_deref() {
            return parse_ground_vector("ground_face_normal", value)
                .map(|normal| Some(GroundFace::Normal(normal)))
                .map_err(|message| parse_failure_logged(message, output, diagnostics));
        }
        if let Some(value) = self.ground_face_point.as_deref() {
            return parse_ground_vector("ground_face_point", value)
                .map(|point| Some(GroundFace::Point(point)))
                .map_err(|message| parse_failure_logged(message, output, diagnostics));
        }
        Ok(None)
    }
}

pub(super) fn check_early_ground(
    args: &mut DirectSliceArgs,
    output: &Path,
) -> Result<(), CliFailure> {
    if let Some(message) = args.saved_transform.take_ground_error() {
        return Err(parse_failure_logged(message, output, &mut args.diagnostics));
    }
    if !args.supports_direct_stl_ground_route() {
        let _ = args.ground.selection(output, &mut args.diagnostics)?;
    }
    Ok(())
}

pub(crate) fn apply_ordered(
    models: &mut [ImportedStl],
    transforms: &[CliSavedProjectTransform],
) -> Result<(), SliceError> {
    ares_core::apply_cli_transforms(models, transforms)
}

pub(crate) fn point_miss_failure(
    output: &Path,
    diagnostics: Option<&mut DiagnosticLog>,
) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let message = "Invalid params: ground_face_point: no face of any object contains the point";
    let stderr = if let Some(log) = diagnostics {
        log.error(format_args!("{message}"));
        String::new()
    } else {
        format!("{message}\n")
    };
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        output,
        stderr,
    )
}

pub(crate) fn parse_failure_logged(
    message: String,
    output: &Path,
    diagnostics: &mut DiagnosticLog,
) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    diagnostics.error(format_args!("{message}"));
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        output,
        String::new(),
    )
}

fn parse_ground_vector(name: &str, value: &str) -> Result<[f64; 3], String> {
    parse_ground_values(name, value)
}

fn parse_ground_values(name: &str, value: &str) -> Result<[f64; 3], String> {
    let parsed = scan_ground_vector(value);
    let vector = parsed.unwrap_or_default();
    let norm = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
    if parsed.is_none()
        || vector.iter().any(|value| !value.is_finite())
        || (name == "ground_face_normal" && norm < 1e-4)
    {
        return Err(format!(
            "Invalid params: {name} expects three comma-separated numbers, got \"{value}\""
        ));
    }
    Ok(vector)
}

/// `sscanf(value, "%lf,%lf,%lf%n", ...)` for the ground transform loop
/// (`OrcaSlicer.cpp:5092-5100`): each conversion skips leading whitespace,
/// literals must match immediately, and nothing may remain after the third.
fn scan_ground_vector(value: &str) -> Option<[f64; 3]> {
    let bytes = value.as_bytes();
    let mut position = 0;
    let mut result = [0.0; 3];
    for (index, item) in result.iter_mut().enumerate() {
        while position < bytes.len() && bytes[position].is_ascii_whitespace() {
            position += 1;
        }
        let (number, consumed) = scan_float(value, position)?;
        *item = number;
        position = consumed;
        if index < 2 {
            if position >= bytes.len() || bytes[position] != b',' {
                return None;
            }
            position += 1;
        }
    }
    (position == bytes.len()).then_some(result)
}

fn scan_float(value: &str, start: usize) -> Option<(f64, usize)> {
    let bytes = value.as_bytes();
    let mut position = start;
    if position < bytes.len() && matches!(bytes[position], b'+' | b'-') {
        position += 1;
    }
    let digits_start = position;
    while position < bytes.len() && bytes[position].is_ascii_digit() {
        position += 1;
    }
    let mut has_digits = position > digits_start;
    if position < bytes.len() && bytes[position] == b'.' {
        position += 1;
        let fraction_start = position;
        while position < bytes.len() && bytes[position].is_ascii_digit() {
            position += 1;
        }
        has_digits |= position > fraction_start;
    }
    if !has_digits {
        return None;
    }
    if position < bytes.len() && matches!(bytes[position], b'e' | b'E') {
        let mut exponent = position + 1;
        if exponent < bytes.len() && matches!(bytes[exponent], b'+' | b'-') {
            exponent += 1;
        }
        let exponent_start = exponent;
        while exponent < bytes.len() && bytes[exponent].is_ascii_digit() {
            exponent += 1;
        }
        if exponent > exponent_start {
            position = exponent;
        }
    }
    let number = value[start..position].parse::<f64>().ok()?;
    Some((number, position))
}
