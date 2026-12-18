use std::path::Path;

use ares_core::GroundFace;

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

pub(crate) fn admit_outcome(
    point_missed: bool,
    laid: bool,
    output: &Path,
    diagnostics: Option<&mut DiagnosticLog>,
) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    if point_missed && !laid {
        let message = "Invalid params: ground_face_point: no face of any object contains the point";
        let stderr = if let Some(log) = diagnostics {
            log.error(format_args!("{message}"));
            String::new()
        } else {
            format!("{message}\n")
        };
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            stderr,
        ));
    }
    Ok(())
}

fn parse_ground_vector(name: &str, value: &str, output: &Path) -> Result<[f64; 3], CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let mut values = value.split(',');
    let parsed = [0, 1, 2].map(|_| values.next().and_then(|part| part.parse::<f64>().ok()));
    let valid = values.next().is_none()
        && parsed.iter().all(Option::is_some)
        && parsed.iter().flatten().all(|value| value.is_finite());
    let vector = parsed.map(|value| value.unwrap_or_default());
    if !valid || (name == "ground_face_normal" && vector == [0.; 3]) {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            format!(
                "Invalid params: {name} expects three comma-separated numbers, got \"{value}\"\n"
            ),
        ));
    }
    Ok(vector)
}
