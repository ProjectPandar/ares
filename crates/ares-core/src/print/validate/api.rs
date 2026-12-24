use super::validate_loaded_project;
use crate::{ConfigOverrides, Project, SliceError, SliceOptions};

/// Validate an option-only STL using its completed print configuration.
pub fn validate_stl(input: impl AsRef<[u8]>, options: &SliceOptions) -> Result<(), SliceError> {
    use crate::project_slice::option_stl::{self, byte_api_error};

    let (project, _) =
        option_stl::load(input.as_ref(), "input.stl", options).map_err(byte_api_error)?;
    project
        .settings()
        .validate_loaded_config(&project.documents().project_settings_raw, true)?;
    validate_loaded_project(project, None, None).map_err(byte_api_error)
}

/// Apply project configuration and validate before an independent processing call.
pub fn validate_project_plate(
    input: impl AsRef<[u8]>,
    plate: Option<u32>,
    overrides: &ConfigOverrides,
) -> Result<(), SliceError> {
    overrides.validate_cli_config()?;
    let mut project = crate::project::load_project_with(input, overrides)?;
    project
        .settings()
        .validate_loaded_config(&project.documents().project_settings_raw, true)?;
    let filament_count = project.cli_filament_count();
    project.initialize_cli_loaded_project_config(filament_count, true);
    validate_loaded_project(project, plate, None)
}
