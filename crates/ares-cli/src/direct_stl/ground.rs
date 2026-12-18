use std::path::Path;

use ares_core::{CliSavedProjectTransform, GroundFace, GroundFaceOutcome, ImportedStl, SliceError};
use clap::ArgMatches;

use crate::{diagnostics::DiagnosticLog, failure::CliFailure};

#[derive(clap::Args)]
pub(crate) struct DirectGroundArgs {
    /// Lay each direct STL object on the largest eligible convex-hull face.
    #[arg(long)]
    ground_largest_face: bool,
    /// Lay each direct STL object on the face closest to an object-space normal.
    #[arg(long, allow_hyphen_values = true, value_name = "NX,NY,NZ")]
    ground_face_normal: Option<String>,
    /// Lay each direct STL object on the face containing an object-space point.
    #[arg(long, allow_hyphen_values = true, value_name = "X,Y,Z")]
    ground_face_point: Option<String>,
}

impl DirectGroundArgs {
    pub(crate) fn requested(&self) -> bool {
        self.ground_largest_face
            || self.ground_face_normal.is_some()
            || self.ground_face_point.is_some()
    }

    pub(crate) fn saved_entries(
        &self,
        matches: &ArgMatches,
    ) -> Vec<(usize, Result<GroundFace, String>)> {
        let mut entries = Vec::new();
        if self.ground_largest_face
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
        entries
    }

    pub(crate) fn selection(&self, output: &Path) -> Result<Option<GroundFace>, CliFailure> {
        let count = usize::from(self.ground_largest_face)
            + usize::from(self.ground_face_normal.is_some())
            + usize::from(self.ground_face_point.is_some());
        if count > 1 {
            return Err(CliFailure::invalid_parameters(
                #[cfg(target_os = "linux")]
                output,
                "Invalid params: ground-face options are mutually exclusive\n".to_owned(),
            ));
        }
        if self.ground_largest_face {
            return Ok(Some(GroundFace::Largest));
        }
        if let Some(value) = self.ground_face_normal.as_deref() {
            return parse_ground_vector("ground_face_normal", value, output)
                .map(|normal| Some(GroundFace::Normal(normal)));
        }
        if let Some(value) = self.ground_face_point.as_deref() {
            return parse_ground_vector("ground_face_point", value, output)
                .map(|point| Some(GroundFace::Point(point)));
        }
        Ok(None)
    }
}

pub(crate) fn apply_ordered(
    models: &mut [ImportedStl],
    transforms: &[CliSavedProjectTransform],
) -> Result<(), SliceError> {
    for &transform in transforms {
        if let CliSavedProjectTransform::Ground(face) = transform {
            apply_ground(models, face)?;
        } else {
            for model in models.iter_mut() {
                model.apply_cli_transform(transform)?;
            }
        }
    }
    Ok(())
}

fn apply_ground(models: &mut [ImportedStl], face: GroundFace) -> Result<(), SliceError> {
    let mut laid = false;
    let mut missed = false;
    for model in models.iter_mut() {
        match model.apply_ground_face(face) {
            GroundFaceOutcome::Laid => laid = true,
            GroundFaceOutcome::PointMiss => missed = true,
            GroundFaceOutcome::NoEligibleFace => {}
        }
    }
    if !laid && missed {
        return Err(SliceError::GroundFacePointMiss);
    }
    Ok(())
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

pub(crate) fn parse_failure(message: String, output: &Path) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        output,
        format!("{message}\n"),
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

fn parse_ground_vector(name: &str, value: &str, output: &Path) -> Result<[f64; 3], CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    parse_ground_values(name, value).map_err(|message| {
        CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            format!("{message}\n"),
        )
    })
}

fn parse_ground_values(name: &str, value: &str) -> Result<[f64; 3], String> {
    let mut values = value.split(',');
    let parsed = [0, 1, 2].map(|_| values.next().and_then(|part| part.parse::<f64>().ok()));
    let valid = values.next().is_none()
        && parsed.iter().all(Option::is_some)
        && parsed.iter().flatten().all(|value| value.is_finite());
    let vector = parsed.map(|value| value.unwrap_or_default());
    if !valid || (name == "ground_face_normal" && vector == [0.; 3]) {
        return Err(format!(
            "Invalid params: {name} expects three comma-separated numbers, got \"{value}\""
        ));
    }
    Ok(vector)
}
