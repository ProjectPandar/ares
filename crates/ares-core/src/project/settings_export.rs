use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Serializer, ser::PrettyFormatter};

use super::{
    load::load_project_for_profiles,
    raw_settings::{ProjectSettingsRaw, RawConfigValue},
};
use crate::{
    ConfigOverrides, ORCA_SLICER_COMPATIBILITY_VERSION, OptionValueKind as Kind,
    PresetCatalogHandle, SliceError, option_definition, option_definitions,
    options::{
        canonical_point, canonical_point_group, canonical_scalar_point, escape_scalar_string,
        flush_matrix, format_number, json_deserialize,
    },
};

/// The arrange step a run performs before it writes the settings
/// (`OrcaSlicer.cpp:5615-5812`).
pub struct SettingsArrange {
    /// The models of the inputs after the project.
    pub later: Vec<crate::CliModel>,
    pub allow_rotations: bool,
    pub allow_multicolor_oneplate: Option<bool>,
}

impl SettingsArrange {
    /// Stores the tower positions the arrange leaves behind, one per plate (`:5782-5803`).
    pub(crate) fn store_towers(
        self,
        project: super::Project,
        raw: &mut ProjectSettingsRaw,
        preparation: (&flush_matrix::PreparationContext, &ConfigOverrides),
    ) -> Result<(), SliceError> {
        let project = crate::plater::initialize_slice_plates(super::Project::merge_saved_project(
            project, self.later,
        ));
        let arranged = crate::plater::arrange_cli_saved_project(
            project,
            (self.allow_rotations, self.allow_multicolor_oneplate, None),
            Some(preparation),
        )?;
        for key in ["wipe_tower_x", "wipe_tower_y"] {
            if let Some(positions) = arranged.documents().project_settings_raw.get(key) {
                raw.insert(key.to_owned(), positions.clone());
            }
        }
        Ok(())
    }
}

/// Produce the standalone Orca `--export-settings` document for a saved FFF 3MF.
///
/// The project bytes are loaded and composed without selecting a plate or slicing.
pub fn export_project_settings(input: impl AsRef<[u8]>) -> Result<Vec<u8>, SliceError> {
    export_saved_settings(input.as_ref(), None)
}

/// Export a saved project using a caller-supplied installation preset catalog.
pub fn export_project_settings_with_catalog(
    input: impl AsRef<[u8]>,
    catalog: &PresetCatalogHandle,
) -> Result<Vec<u8>, SliceError> {
    export_saved_settings(input.as_ref(), Some(catalog))
}

fn export_saved_settings(
    input: &[u8],
    catalog: Option<&PresetCatalogHandle>,
) -> Result<Vec<u8>, SliceError> {
    let (project, preparation) = load_project_for_profiles(input, "")?;
    export_loaded_project_settings(project, preparation, catalog, None)
}

pub(crate) fn export_loaded_project_settings(
    mut project: super::Project,
    mut preparation: flush_matrix::PreparationContext,
    catalog: Option<&PresetCatalogHandle>,
    arrange: Option<SettingsArrange>,
) -> Result<Vec<u8>, SliceError> {
    project = project.recenter_cli_once(None, false)?;
    let overrides = ConfigOverrides::default();
    let filament_count = project.cli_filament_count();
    // OrcaSlicer.cpp:1894 creates upward_compatible_machine only for a BBL-family 3MF;
    // non-BBL saved input keeps the plain slice's sparse config and two preset columns.
    if project.documents().bbl_family_3mf {
        project.initialize_cli_loaded_project_config(filament_count);
    } else {
        project.initialize_non_bbl_saved_cli_project_config();
    }
    let documents = project.documents();
    let mut raw = if documents.bbl_family_3mf
        && let Some(catalog) = catalog
    {
        // OrcaSlicer.cpp:3167–3200 fills the missing suffix from the retained
        // machine and process before completing FullPrintConfig defaults.
        let embedded = documents.project_settings_raw.clone();
        let (refreshed, retained_thumbnails) = if embedded.load_interrupted() {
            let (mut raw, retained) = catalog.refresh_direct(&embedded, (false, true))?;
            crate::profiles::RetainedConnectionFields::Reset.apply_defaults(&mut raw)?;
            (raw, retained)
        } else {
            (catalog.refresh_direct_filaments(&embedded)?, false)
        };
        preparation.bind_loaded_nozzle_count(&refreshed)?;
        if refreshed.contains_key("flush_volumes_matrix") {
            refreshed
        } else {
            // OrcaSlicer.cpp:2775–2815 loads retained filaments before flush preparation.
            project.apply_project_preset_refresh(refreshed, &overrides, retained_thumbnails)?;
            project.documents().project_settings_raw.clone()
        }
    } else {
        documents.project_settings_raw.clone()
    };
    if let Some(arrange) = arrange {
        arrange.store_towers(project.clone(), &mut raw, (&preparation, &overrides))?;
    }
    export_prepared_settings(&project, raw, &preparation, &overrides, filament_count)
}

pub(crate) fn export_prepared_settings(
    project: &super::Project,
    mut raw: ProjectSettingsRaw,
    preparation: &flush_matrix::PreparationContext,
    overrides: &ConfigOverrides,
    filament_count: usize,
) -> Result<Vec<u8>, SliceError> {
    // OrcaSlicer.cpp:4276–4284 validates the merged config before all actions.
    project.settings().validate_loaded_config(&raw, true)?;
    // OrcaSlicer.cpp:3865–4031 rebuilds the flush matrix when its predicate holds;
    // otherwise an existing matrix is left unchanged before default completion.
    prepare_flush(project, &mut raw, preparation, overrides, filament_count)?;
    crate::project::export::complete_print_compatible_printers(&mut raw, project.settings());
    export_loaded_settings(raw, filament_count)
}

pub(super) fn prepare_flush(
    project: &super::Project,
    raw: &mut ProjectSettingsRaw,
    preparation: &flush_matrix::PreparationContext,
    overrides: &ConfigOverrides,
    filament_count: usize,
) -> Result<(), SliceError> {
    let source = project.settings();
    let mut settings = source.clone();
    // The typed default contains an empty name, not a loaded filament slot.
    settings
        .project
        .preset
        .filament_settings_id
        .0
        .truncate(filament_count);
    flush_matrix::prepare(&mut settings, raw, preparation, overrides)?;
    write_flush(raw, &settings, source);
    Ok(())
}

/// `OrcaSlicer.cpp:3849-4023` writes the padded colours and the new flush matrix into the config.
pub(crate) fn write_flush(
    raw: &mut ProjectSettingsRaw,
    prepared: &crate::ProjectSettings,
    source: &crate::ProjectSettings,
) {
    let colours = &prepared.filament.gcode.filament_colour;
    if *colours != source.filament.gcode.filament_colour {
        raw.insert_strings("filament_colour", &colours.0);
    }
    let print = &prepared.project.print;
    let original = &source.project.print;
    if print.flush_volumes_matrix != original.flush_volumes_matrix
        || !raw.contains_key("flush_volumes_matrix")
    {
        raw.insert_strings(
            "flush_volumes_matrix",
            &print
                .flush_volumes_matrix
                .0
                .iter()
                .copied()
                .map(format_number)
                .collect::<Vec<_>>(),
        );
    }
    if print.flush_multiplier != original.flush_multiplier {
        raw.insert_strings(
            "flush_multiplier",
            &print
                .flush_multiplier
                .0
                .iter()
                .map(|value| format_number(value.0))
                .collect::<Vec<_>>(),
        );
    }
}

pub(crate) fn export_loaded_settings(
    mut raw: ProjectSettingsRaw,
    filament_count: usize,
) -> Result<Vec<u8>, SliceError> {
    // OrcaSlicer.cpp:4250–4259: apply FullPrintConfig before the final layout of
    // per-variant vectors. The retained preset values already loaded take precedence.
    crate::project::load::supply_wipe_tower_defaults(&mut raw);
    for definition in option_definitions() {
        if definition.full_config_default
            && !raw.contains_key(definition.key)
            && !crate::profiles::is_connection_option(definition.key)
        {
            let value = json_deserialize::decode(definition.kind, definition.default_wire_value)
                .map_err(|error| {
                    SliceError::InvalidInput(format!("{}: {error}", definition.key))
                })?;
            raw.insert(definition.key.to_owned(), value);
        }
    }
    crate::project::export::normalize_export_settings(&mut raw);
    for key in ["different_settings_to_system", "inherits_group"] {
        if !raw.contains_key(key) {
            raw.insert_strings(key, &vec![String::new(); filament_count + 2]);
        }
    }
    let mut document = BTreeMap::from([
        ("from", Setting::Scalar("project".to_owned())),
        ("name", Setting::Scalar("project_settings".to_owned())),
        (
            "version",
            Setting::Scalar(ORCA_SLICER_COMPATIBILITY_VERSION.to_owned()),
        ),
    ]);
    for definition in option_definitions() {
        if let Some(value) = raw.get(definition.key) {
            let value = setting(definition.key, definition.kind, value).map_err(|error| {
                SliceError::InvalidInput(format!("{}: {error}", definition.key))
            })?;
            document.insert(definition.key, value);
        }
    }
    let mut output = Vec::new();
    document
        .serialize(&mut Serializer::with_formatter(
            &mut output,
            PrettyFormatter::with_indent(b"\t"),
        ))
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    output.push(b'\n');
    Ok(output)
}

#[derive(Serialize)]
#[serde(untagged)]
enum Setting {
    Scalar(String),
    Vector(Vec<String>),
}

/// `ConfigBase::save_to_json` (`Config.cpp:1557-1605`) for one preset document:
/// the three headers plus every registered option present in `raw`, keys sorted
/// by the `BTreeMap`, tab indentation and a trailing newline.
pub(crate) fn write_preset_document(
    raw: &ProjectSettingsRaw,
    name: &str,
    from: &str,
    version: &str,
) -> Result<Vec<u8>, SliceError> {
    let mut document: BTreeMap<String, Setting> = BTreeMap::from([
        ("from".to_owned(), Setting::Scalar(from.to_owned())),
        ("name".to_owned(), Setting::Scalar(name.to_owned())),
        ("version".to_owned(), Setting::Scalar(version.to_owned())),
    ]);
    for (key, value) in raw.entries() {
        let value = match option_definition(key) {
            Some(definition) => setting(key, definition.kind, value)
                .map_err(|error| SliceError::InvalidInput(format!("{key}: {error}")))?,
            None => match value {
                RawConfigValue::List(values) => Setting::Vector(
                    values
                        .iter()
                        .map(|item| item.token().unwrap_or_default())
                        .collect(),
                ),
                RawConfigValue::Null => Setting::Scalar("nil".to_owned()),
                other => Setting::Scalar(other.token().unwrap_or_default()),
            },
        };
        document.insert(key.clone(), value);
    }
    let mut output = Vec::new();
    document
        .serialize(&mut Serializer::with_formatter(
            &mut output,
            PrettyFormatter::with_indent(b"\t"),
        ))
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    output.push(b'\n');
    Ok(output)
}

// ConfigBase::save_to_json (Config.cpp:1564–1589) uses serialize/vserialize,
// not the delimiter-joined wire for a vector or the escaped wire for ordinary strings.

pub(crate) fn ensure_int_nil_sentinel_serializable(
    key: &str,
    kind: Kind,
    value: &RawConfigValue,
) -> Result<(), String> {
    if kind != Kind::Ints {
        return Ok(());
    }
    let sentinel = crate::options::INTEGER_NIL_SENTINEL;
    let rendered = match value {
        RawConfigValue::List(items) => items
            .iter()
            .filter_map(RawConfigValue::token)
            .collect::<Vec<_>>(),
        RawConfigValue::Text(text) => text.split(',').map(str::trim).map(str::to_owned).collect(),
        other => other.token().into_iter().collect(),
    };
    if rendered.iter().any(|token| token == sentinel) {
        return Err(crate::options::nil_sentinel_serialization_error(Some(key)));
    }
    Ok(())
}

fn setting(key: &str, kind: Kind, value: &RawConfigValue) -> Result<Setting, String> {
    ensure_int_nil_sentinel_serializable(key, kind, value)?;
    if let RawConfigValue::List(values) = value {
        let items = values
            .iter()
            .map(|item| element(kind, item))
            .collect::<Result<_, _>>()?;
        return Ok(Setting::Vector(items));
    }
    let mut text = element(kind, value)?;
    if matches!(key, "bed_custom_texture" | "bed_custom_model") {
        text = escape_scalar_string(&text);
    }
    Ok(Setting::Scalar(text))
}

pub(crate) fn element(kind: Kind, value: &RawConfigValue) -> Result<String, String> {
    let text = match value {
        RawConfigValue::Text(text) => text.clone(),
        RawConfigValue::List(items) if kind == Kind::PointsGroups => {
            return items
                .iter()
                .map(|item| element(Kind::Points, item))
                .collect::<Result<Vec<_>, _>>()
                .map(|points| points.join(","));
        }
        RawConfigValue::Null => "nil".to_owned(),
        other => other
            .token()
            .ok_or_else(|| "expected a config option".to_owned())?,
    };
    if !matches!(kind, Kind::Point | Kind::Points | Kind::PointsGroups)
        && (text == "nil" || text.is_empty())
    {
        return Ok(text);
    }
    match kind {
        Kind::Float | Kind::Floats | Kind::FloatsNullable => number(Kind::Float, &text),
        Kind::FloatOrPercent | Kind::FloatsOrPercents => number(Kind::FloatOrPercent, &text),
        Kind::Percent | Kind::Percents | Kind::PercentsNullable => number(Kind::Percent, &text),
        Kind::Int | Kind::Ints | Kind::IntsNullable => {
            json_deserialize::scalar_token(Kind::Int, &text)?
                .parse::<i32>()
                .map(|value| value.to_string())
                .map_err(|error| error.to_string())
        }
        Kind::Bool | Kind::Bools | Kind::BoolsNullable => {
            json_deserialize::scalar_token(Kind::Bool, &text).map(|text| text.into_owned())
        }
        Kind::Point => canonical_scalar_point(&text).map_err(str::to_owned),
        Kind::Points => Ok(canonical_point(&text)),
        Kind::PointsGroups => Ok(canonical_point_group(&text)),
        Kind::String | Kind::Strings | Kind::Enum | Kind::Enums | Kind::EnumsNullable => Ok(text),
    }
}

fn number(kind: Kind, value: &str) -> Result<String, String> {
    let token = json_deserialize::scalar_token(kind, value)?;
    let number = token
        .trim_end_matches('%')
        .parse::<f64>()
        .map_err(|error| error.to_string())?;
    if !number.is_finite() {
        return Err("expected a finite number".to_owned());
    }
    let mut text = format_number(number);
    if kind == Kind::Percent || token.ends_with('%') {
        text.push('%');
    }
    Ok(text)
}
