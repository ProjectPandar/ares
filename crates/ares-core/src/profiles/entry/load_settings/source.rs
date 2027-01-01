use super::LoadSettingsSliceRequest;
use crate::{
    SliceError,
    profiles::{
        ProjectPresetPolicy, ProjectPresetRefresh,
        load_settings::{LoadSettingsRequest, compose_project_load_settings},
    },
    project_slice::{ProfileInput, ProjectInput, ProjectSource},
};

pub(crate) fn with_load_settings_source<T>(
    (input, bytes, embedded_raw): (
        ProjectInput<'_>,
        &[u8],
        Option<&crate::project::raw_settings::ProjectSettingsRaw>,
    ),
    request: LoadSettingsSliceRequest<'_>,
    refresh: Option<ProjectPresetRefresh<'_>>,
    stl_slice: bool,
    body: impl FnOnce(ProjectSource<'_>) -> Result<T, SliceError>,
) -> Result<T, SliceError> {
    let LoadSettingsSliceRequest {
        filename,
        catalog_json,
        loaded_sources,
        uptodate,
        settings,
        filaments,
        plate,
        overrides,
        placement,
        orient,
        sliced_plate,
    } = request;
    // Model input carries its own geometry; byte loaders need the filename.
    if filename.is_empty() && !matches!(&input, ProjectInput::Model(..)) {
        return Err(SliceError::InvalidInput(
            "model filename is required".to_owned(),
        ));
    }
    let request = LoadSettingsRequest {
        loaded_sources,
        settings,
        filaments,
        overrides,
    };
    let overlay = stl_slice && !uptodate && overrides.is_empty();
    let format = input.format();
    let (mut composed, load_names) =
        compose_project_load_settings((format, bytes, embedded_raw), &request, overlay)?;
    if matches!(input, ProjectInput::SavedModel(_)) && settings.is_empty() && filaments.is_empty() {
        // OrcaSlicer.cpp:2793,3167-3200: with no CLI preset files supplied, keep
        // preset identity fields empty so retained system machine/process refresh
        // does not treat `Default Printer` / `Default Setting` as replacements.
        let project = &mut composed.profile.settings.project;
        project.preset.printer_settings_id.0.clear();
        project.preset.print_settings_id.0.clear();
        project.preset.filament_settings_id.0.clear();
        project.gcode.filament_ids.0.clear();
        composed.raw = crate::project::raw_settings::ProjectSettingsRaw::default();
    }
    // A retained system catalog can supply missing options without --uptodate.
    let refresh = refresh.map(|refresh| refresh.with_cli_uptodate(uptodate));
    let catalog = catalog_json
        .map(crate::profiles::project_selection::loaded_catalog)
        .transpose()?;
    // STEP keeps its existing validation policy.
    let step_input = format == crate::InputFormat::Step;
    body(ProjectSource {
        filename,
        loaded: None,
        input,
        plate,
        profile: Some(ProfileInput {
            filename,
            composed: &composed.profile,
            raw: &composed.raw,
            filament_raws: &composed.filament_raws,
            full_fff_config: None,
            load_names: Some(&load_names),
            default_bed_type: load_names.machine_default_bed_type,
            process_sets_bed_type: load_names.process_sets_bed_type,
            retained_refresh: refresh.or_else(|| {
                catalog
                    .as_ref()
                    .map(|catalog| crate::profiles::ProjectPresetRefresh {
                        source: crate::profiles::project_refresh::RefreshSource::Catalog {
                            catalog,
                            skip_modified_gcodes: false,
                        },
                        policy: ProjectPresetPolicy::Cli { uptodate },
                        placement,
                        opened: None,
                    })
            }),
            placement,
            enable_timelapse: false,
        }),
        refresh: None,
        system_catalog: None,
        overrides,
        validate_print: !step_input,
        validate_post_process: input.has_embedded_3mf(),
        validate_config: true,
        validate_loaded_config: !step_input,
        stop_after_validation: false,
        skip_modified_gcodes: false,
        allow_mix_temp: false,
        cli: true,
        cli_mixed_filament_checks: true,
        orient,
        upward: None,
        sliced_plate: Some(sliced_plate),
        max_triangle_count: 0,
        custom_gcodes: None,
        downward: None,
        hub_ams: None,
        edits: &crate::plater::NO_EDITS,
        orientation_diagnostic: None,
        transforms: Vec::new(),
    })
}
