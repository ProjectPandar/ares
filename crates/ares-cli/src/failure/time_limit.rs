use std::path::Path;

use ares_core::SlicedPlate;

use super::CliFailure;

impl CliFailure {
    pub(crate) fn slicing_time_exceeds_limit(
        _output: &Path,
        (id, settings): (u32, (f64, i32, f64)),
        _timing: (i64, String),
        completed: Vec<(u32, SlicedPlate)>,
    ) -> Self {
        let failure = Self::admission_error(
            #[cfg(target_os = "linux")]
            _output,
            String::new(),
            -58,
            #[cfg(target_os = "linux")]
            id,
            "Slicing time of a certain plate exceeds the limit. Please simplify the model or use a larger slicing layer height.",
        )
        .with_stl_reports((id, Some(settings)), completed);
        #[cfg(target_os = "linux")]
        let failure = match failure {
            Self::Family(mut family) => {
                let plate = family
                    .completed
                    .last_mut()
                    .expect("the timed plate was reported");
                (plate.sliced_time, plate.warning_message) = _timing;
                Self::Family(family)
            }
            other => other,
        };
        failure
    }
}
