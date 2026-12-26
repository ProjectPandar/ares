use crate::{
    ConfigOverrides, GenerationMetadata, Project, SliceError, SliceOptions, SlicerContext,
    options::{flush_matrix::PreparationContext, json_deserialize, registry::option_definitions},
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

use super::{ProjectInput, ProjectSource};

#[derive(Clone, Copy)]
pub(crate) enum Input<'a> {
    Bytes(&'a [u8], &'a str),
    Imported(&'a crate::ImportedStl),
}

pub(crate) fn load(
    input: &[u8],
    filename: &str,
    options: &SliceOptions,
) -> Result<(Project, PreparationContext), SliceError> {
    load_input(
        Input::Bytes(input, filename),
        options,
        &ConfigOverrides::default(),
    )
}

pub(crate) fn default_settings_with_overrides(
    options: &SliceOptions,
    overrides: &ConfigOverrides,
) -> Result<
    (
        crate::ProjectSettings,
        ProjectSettingsRaw,
        PreparationContext,
    ),
    SliceError,
> {
    let mut raw = ProjectSettingsRaw::default();
    for (key, value) in options.values() {
        let value = serde_json::from_value::<RawConfigValue>(value.clone())
            .map_err(|error| SliceError::InvalidInput(format!("invalid {key}: {error}")))?;
        raw.insert(key.clone(), value);
    }
    raw.handle_legacy();
    raw.normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    raw.normalize_scalar_arrays()
        .map_err(SliceError::InvalidInput)?;

    // OrcaSlicer.cpp:3202–3205,4157–4223: no loaded filament preset columns.
    let changed = raw
        .entries()
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    let keys = changed.iter().map(String::as_str).collect::<Vec<_>>();
    raw.insert_strings("inherits_group", &[String::new(), String::new()]);
    raw.insert_strings(
        "different_settings_to_system",
        &[String::new(), String::new()],
    );
    crate::options::overrides::dirty_columns::record_changed(&mut raw, &keys)?;
    if !raw.contains_key("print_compatible_printers") {
        raw.insert_strings("print_compatible_printers", &[]);
    }
    let preparation = PreparationContext::without_saved_project(overrides);
    overrides.apply(&mut raw)?;

    // OrcaSlicer.cpp:4248–4259: overlay the options on the static FFF
    // FullPrintConfig, then normalize the completed filament vectors.
    for def in option_definitions() {
        if def.full_config_default && !raw.contains_key(def.key) {
            let value =
                json_deserialize::decode(def.kind, def.default_wire_value).map_err(|error| {
                    SliceError::InvalidInput(format!("invalid default {}: {error}", def.key))
                })?;
            raw.insert(def.key.to_owned(), value);
        }
    }
    raw.normalize_filament_values_to_variants();
    // PrintApply.cpp:1345–1347 creates these IDs even without selected presets.
    for key in [
        "print_settings_id",
        "printer_settings_id",
        "filament_settings_id",
    ] {
        if !raw.contains_key(key) {
            let def = crate::option_definition(key).unwrap();
            let default = json_deserialize::decode(def.kind, def.default_wire_value)
                .map_err(SliceError::InvalidInput)?;
            raw.insert(key.to_owned(), default);
        }
    }
    let settings = json_deserialize::deserialize_config_values_ref(raw.as_map())
        .map_err(SliceError::InvalidInput)?
        .resolve();
    Ok((settings, raw, preparation))
}

pub(crate) fn bed_center_of(project: &Project) -> [f64; 2] {
    super::profile_entry::bed_center(&project.settings().printer.remaining.printable_area)
}

pub(crate) fn load_input(
    input: Input<'_>,
    options: &SliceOptions,
    overrides: &ConfigOverrides,
) -> Result<(Project, PreparationContext), SliceError> {
    let (settings, raw, preparation) = default_settings_with_overrides(options, overrides)?;
    let mut project = match input {
        Input::Bytes(bytes, filename) => match crate::InputFormat::detect(bytes) {
            crate::InputFormat::Step => {
                let meshes =
                    crate::step::load_step_meshes(bytes, crate::CadImportOptions::default())
                        .map_err(SliceError::model_read)?;
                let (volumes, ground_z) = crate::cad::build_cad_volumes(filename, meshes)
                    .map_err(SliceError::model_read)?;
                Project::from_cad_volumes(filename, volumes, ground_z, settings, raw)
            }
            _ => {
                let imported =
                    crate::ImportedStl::read(bytes, filename).map_err(SliceError::model_read)?;
                Project::from_imported_stl(imported, settings, raw)
            }
        },
        Input::Imported(imported) => Project::from_imported_stl(imported.clone(), settings, raw),
    };
    let center = bed_center_of(&project);
    project.center_instances_around_point(center);
    Ok((project, preparation))
}

pub async fn slice_stl_validated(
    input: impl AsRef<[u8]>,
    options: SliceOptions,
) -> Result<Vec<u8>, SliceError> {
    slice(input.as_ref(), "input.stl", &options, true).map_err(byte_api_error)
}

pub async fn slice_stl_named_validated(
    input: impl AsRef<[u8]>,
    filename: &str,
    options: SliceOptions,
) -> Result<Vec<u8>, SliceError> {
    slice(input.as_ref(), filename, &options, true)
}

/// Option-only STL action with the existing plate report output.
pub async fn slice_cli_stl_with_defaults(
    input: &[u8],
    filename: &str,
    report: &mut crate::SlicedPlate,
) -> Result<Vec<u8>, SliceError> {
    slice_cli_stl_with_defaults_processed(input, filename, report, false, SlicerContext::new(0))
        .await
        .map(|processed| processed.gcode)
}

pub async fn slice_cli_stl_with_defaults_processed(
    input: &[u8],
    filename: &str,
    report: &mut crate::SlicedPlate,
    record_moves: bool,
    context: SlicerContext<'_>,
) -> Result<crate::ProcessedGCode, SliceError> {
    slice_cli_stl_with_defaults_processed_with_overrides(
        input,
        filename,
        (report, record_moves),
        &ConfigOverrides::default(),
        context,
    )
    .await
}

pub async fn slice_cli_stl_with_defaults_processed_with_overrides(
    input: &[u8],
    filename: &str,
    (report, record_moves): (&mut crate::SlicedPlate, bool),
    overrides: &ConfigOverrides,
    context: SlicerContext<'_>,
) -> Result<crate::ProcessedGCode, SliceError> {
    slice_with_report(
        Input::Bytes(input, filename),
        &SliceOptions::default(),
        (true, record_moves),
        (Some(report), overrides),
        context,
    )
}

/// Slice a previously imported STL using the direct action's default configuration.
pub async fn slice_imported_stl_with_defaults_processed(
    input: &crate::ImportedStl,
    report: &mut crate::SlicedPlate,
    record_moves: bool,
    context: SlicerContext<'_>,
) -> Result<crate::ProcessedGCode, SliceError> {
    slice_imported_stl_with_defaults_processed_with_overrides(
        input,
        (report, record_moves),
        &ConfigOverrides::default(),
        context,
    )
    .await
}

pub async fn slice_imported_stl_with_defaults_processed_with_overrides(
    input: &crate::ImportedStl,
    (report, record_moves): (&mut crate::SlicedPlate, bool),
    overrides: &ConfigOverrides,
    context: SlicerContext<'_>,
) -> Result<crate::ProcessedGCode, SliceError> {
    slice_with_report(
        Input::Imported(input),
        &SliceOptions::default(),
        (true, record_moves),
        (Some(report), overrides),
        context,
    )
}

pub(crate) fn slice(
    bytes: &[u8],
    filename: &str,
    options: &SliceOptions,
    validated: bool,
) -> Result<Vec<u8>, SliceError> {
    slice_with_report(
        Input::Bytes(bytes, filename),
        options,
        (validated, false),
        (None, &ConfigOverrides::default()),
        SlicerContext::new(0),
    )
    .map(|processed| processed.gcode)
}

fn slice_with_report(
    input: Input<'_>,
    options: &SliceOptions,
    (validated, record_moves): (bool, bool),
    (sliced_plate, overrides): (Option<&mut crate::SlicedPlate>, &ConfigOverrides),
    context: SlicerContext<'_>,
) -> Result<crate::ProcessedGCode, SliceError> {
    super::slice_source(
        ProjectSource {
            filename: "",
            input: ProjectInput::OptionStl { input, options },
            validate_print: validated,
            validate_loaded_config: validated,
            sliced_plate,
            overrides,
            max_triangle_count: 0,
            cli: true,
            cli_mixed_filament_checks: true,
            ..ProjectSource::from(&[][..])
        },
        GenerationMetadata::default(),
        record_moves,
        context,
    )
}

pub(crate) fn byte_api_error(error: SliceError) -> SliceError {
    match error {
        SliceError::ModelRead(error) => *error,
        SliceError::Validate { message, .. } => SliceError::InvalidInput(message),
        other => other,
    }
}
