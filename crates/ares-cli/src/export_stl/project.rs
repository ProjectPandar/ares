use ares_core::{CliInspectOptions, SavedProjectDiagnostic, SliceError, StlExport};

use crate::preset_sources::{ExportPresets, as_load_settings_files};

use super::validate::ExportRequest;

pub(super) fn export_transformed_inputs(
    inputs: &[(&[u8], &str)],
    input_path: &str,
    loaded: Option<&ExportPresets>,
    args: &ExportRequest<'_>,
) -> Result<(Vec<StlExport>, Vec<SavedProjectDiagnostic>), SliceError> {
    let settings = loaded
        .map(|presets| as_load_settings_files(&presets.settings))
        .unwrap_or_default();
    let filaments = loaded
        .map(|presets| as_load_settings_files(&presets.filaments))
        .unwrap_or_default();
    let options = CliInspectOptions {
        loaded_sources: loaded.map(|presets| &presets.sources),
        transforms: &args.transforms,
        arrange: Some(args.arrange),
        allow_rotations: args.arrange_options.0,
        align_to_y_axis: args.arrange_options.1,
        orient: args.orient,
        ensure_on_bed: args.ensure_on_bed,
        enable_timelapse: args.enable_timelapse,
        saved_refreshed: false,
        preloaded: None,
        clone_objects: &args.clone_objects,
        load_filament_ids: &args.load_filament_ids,
        repetitions: args.repetitions,
        plate: args
            .selection
            .and_then(|selection| u32::try_from(selection).ok())
            .filter(|&plate| plate > 0),
    };
    let project = ares_core::load_cli_inspect_project_with_options(
        inputs,
        &settings,
        &filaments,
        &args.overrides,
        options,
    )?;
    let artifacts = ares_core::export_project_stls(&project, input_path)?;
    let palette = project.cli_palette_diagnostics(&args.overrides)?;
    Ok((artifacts, palette))
}
