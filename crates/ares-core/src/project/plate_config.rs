//! Plate-scoped configuration overrides from `model_settings.config`.
//!
//! OrcaSlicer stores a small set of options inside each plate's metadata
//! block (`BBS_3MF_Importer::_extract_model_config_from_mb_plate`,
//! `bbs_3mf.cpp:4420-4564`) and applies the plate config over the resolved
//! print config before slicing (`OrcaSlicer.cpp:5979`,
//! `new_print_config.apply(*part_plate->config())`). The plate value
//! therefore wins over `project_settings.config` — e.g. a project-level
//! `filament_map_mode = Manual` is overridden by the plate's
//! `Auto For Flush` and the G-code config block dumps the plate value.

use serde::{Deserialize, de::value::StrDeserializer};

use crate::options::{
    NozzleInventory, NozzleVolumeType, OrcaBool, OrcaFloat, OrcaInt, OrcaInts, OrcaString,
    ProcessPrintSequence, ProjectBedType, ProjectFilamentMapMode, ProjectSettings,
};

use super::model_settings::Metadata;
use super::raw_settings::ProjectSettingsRaw;
use crate::{ConfigOverrides, SliceError};

pub(super) fn supports_multi_nozzle(raw: &ProjectSettingsRaw) -> bool {
    raw.get("extruder_max_nozzle_count")
        .and_then(|value| value.token())
        .is_some_and(|wire| {
            wire.split([';', ',']).any(|token| {
                token
                    .parse::<i32>()
                    .is_ok_and(|count| count > 1 && count != i32::MAX)
            })
        })
}

pub(super) fn apply_cli_filament_maps(
    settings: &mut ProjectSettings,
    raw: &mut ProjectSettingsRaw,
    overrides: &ConfigOverrides,
    new_extruder_count: usize,
) -> Result<(), SliceError> {
    let Some((selected, maps)) = &overrides.cli_filament_maps else {
        return Ok(());
    };
    let gcode = &mut settings.project.gcode;
    // OrcaSlicer.cpp:6730–6734,6924–6926 uses the explicit mode over the plate for both checks and slicing.
    if let Some([mode]) = overrides.tokens("filament_map_mode") {
        gcode.filament_map_mode = parse_map_mode(mode).expect("validated CLI filament map mode");
    }
    let extruder_count = new_extruder_count;
    let multiple_extruders = extruder_count > 1;
    let rack = supports_multi_nozzle(raw);
    // OrcaSlicer.cpp:6819–6836,6873–6877 uses CLI presence, independent of saved maps.
    if multiple_extruders
        && gcode.filament_map_mode == ProjectFilamentMapMode::NozzleManual
        && (!rack
            || (*selected
                && (maps.extruders.is_none() || maps.nozzles.is_none() || maps.volumes.is_none())))
    {
        return Err(SliceError::NozzleManualAdmission);
    }

    maps.apply_to_plate(gcode);
    // OrcaSlicer.cpp:4168 copies explicit CLI maps into m_print_config before
    // plate setup normalizes the extruder map (:6770-6809) or synthesizes the
    // Manual volume map (:6838-6867); keep those changes off project_settings_raw.
    for (key, values) in [
        ("filament_map", maps.extruders.as_deref()),
        ("filament_nozzle_map", maps.nozzles.as_deref()),
        ("filament_volume_map", maps.volumes.as_deref()),
    ] {
        if let Some(values) = values {
            let serialized: Vec<_> = values.iter().map(i32::to_string).collect();
            raw.insert_strings(key, &serialized);
        }
    }
    if *selected
        && rack
        && multiple_extruders
        && gcode.filament_map_mode == ProjectFilamentMapMode::Manual
    {
        // OrcaSlicer.cpp:3478–3487,6901–6928 starts from the sized head types and the
        // command-line volume map; the saved map of the plate does not count.
        let types = gcode.nozzle_volume_type.0.clone();
        let inventory = NozzleInventory::read(raw);
        let count = settings.project.preset.filament_settings_id.0.len();
        let mut volumes = maps.volumes.clone().unwrap_or_default();
        volumes.resize(count, NozzleVolumeType::Standard as i32);
        for (volume, head) in volumes.iter_mut().zip(&gcode.filament_map.0) {
            // A nozzle outside the printer means nozzle 1 (OrcaSlicer.cpp:6872-6876).
            let index = usize::try_from(head.0)
                .ok()
                .filter(|id| (1..=extruder_count).contains(id))
                .map_or(0, |id| id - 1);
            let nozzle = types[index];
            if nozzle != NozzleVolumeType::Hybrid
                && inventory
                    .counts()
                    .get(index)
                    .is_none_or(|types| types.len() <= 1)
            {
                *volume = nozzle as i32;
            }
        }
        gcode.filament_volume_map = OrcaInts(volumes.into_iter().map(OrcaInt).collect());
    }
    Ok(())
}

/// The plate metadata keys OrcaSlicer deserializes into `PartPlate::config`
/// (`bbs_3mf.cpp:4418-4565`); each maps to the owning settings group field.
pub(crate) fn apply_plate_config_overrides(settings: &mut ProjectSettings, metadata: &[Metadata]) {
    let mut bed_type = ProjectBedType::DefaultPlate;
    // PartPlate::init (PartPlate.cpp:264) sets the mode before applying saved metadata.
    settings.project.gcode.filament_map_mode = ProjectFilamentMapMode::AutoForFlush;
    for item in metadata {
        match item.key.as_str() {
            // `fmmDefault` is never written to the file; every stored value is
            // a concrete mode (`bbs_3mf.cpp:4445-4449` skips only legacy
            // "Auto" — mapped to AutoForFlush here like upstream, which leaves
            // the default for it).
            "filament_map_mode" => {
                if let Some(mode) = parse_map_mode(&item.value) {
                    settings.project.gcode.filament_map_mode = mode;
                }
            }
            // The plate attribute is `filament_maps` (plural;
            // `bbs_3mf.cpp:4451` FILAMENT_MAP_ATTR) applied to the
            // singular `filament_map` config key.
            "filament_maps" | "filament_map" => {
                if let Some(map) = parse_plate_filament_map(&item.value) {
                    settings.project.gcode.filament_map =
                        OrcaInts(map.into_iter().map(OrcaInt).collect());
                }
            }
            "filament_volume_maps" => {
                if let Some(map) = parse_plate_volume_map(&item.value) {
                    settings.project.gcode.filament_volume_map =
                        OrcaInts(map.into_iter().map(OrcaInt).collect());
                }
            }
            "bed_type" => {
                // bbs_3mf.cpp:4641–4646 initializes btPC before parsing any present value.
                bed_type = parse_bed_type(&item.value).unwrap_or(ProjectBedType::CoolPlate);
            }
            "print_sequence" => {
                if let Some(sequence) = parse_print_sequence(&item.value) {
                    settings.process.print.print_sequence = sequence;
                }
            }
            "first_layer_print_sequence" => {
                if let Some(sequence) = parse_int_list(&item.value) {
                    settings.project.print.first_layer_print_sequence =
                        OrcaInts(sequence.iter().map(|&v| OrcaInt(v)).collect());
                }
            }
            "other_layers_print_sequence" => {
                if let Some(sequence) = parse_int_list(&item.value) {
                    settings.project.print.other_layers_print_sequence =
                        OrcaInts(sequence.iter().map(|&v| OrcaInt(v)).collect());
                }
            }
            "other_layers_print_sequence_nums" => {
                if let Ok(count) = item.value.trim().parse::<i32>() {
                    settings.project.print.other_layers_print_sequence_nums = OrcaInt(count);
                }
            }
            "imex_parallel_mode" | "ixex_parallel_mode" => {
                settings.process.object.imex_parallel_mode = OrcaString(item.value.clone());
            }
            "imex_head_filament_map" => {
                settings.process.object.imex_head_filament_map = OrcaString(item.value.clone());
            }
            "spiral_mode" => {
                settings.process.print.spiral_mode = OrcaBool(parse_plate_spiral_mode(&item.value));
            }
            "skirt_start_angle" => {
                if let Some(angle) = parse_plate_skirt_start_angle(&item.value) {
                    settings.process.object.skirt_start_angle = OrcaFloat(angle);
                }
            }
            _ => {}
        }
    }
    settings.project.print.curr_bed_type = bed_type.resolve(settings.project.print.curr_bed_type);
}

/// The loaded plate's own `spiral_mode` key (`bbs_3mf.cpp:4663-4667`).
pub(crate) fn own_spiral_mode(metadata: &[Metadata]) -> Option<bool> {
    metadata
        .iter()
        .rfind(|item| item.key == "spiral_mode")
        .map(|item| parse_plate_spiral_mode(&item.value))
}

/// Writes or erases a plate's `spiral_mode` metadata (`bbs_3mf.cpp:8485-8487`).
/// Writes or erases a plate's `imex_parallel_mode` metadata (`bbs_3mf.cpp:8510-8512`).
pub(crate) fn write_plate_imex_mode(metadata: &mut Vec<Metadata>, value: Option<&str>) {
    metadata.retain(|item| {
        !matches!(
            item.key.as_str(),
            "imex_parallel_mode" | "ixex_parallel_mode"
        )
    });
    if let Some(value) = value.filter(|mode| !mode.is_empty() && *mode != "primary") {
        metadata.push(Metadata {
            key: "imex_parallel_mode".to_owned(),
            value: value.to_owned(),
        });
    }
}

/// Writes or erases a plate's `imex_head_filament_map` metadata (`bbs_3mf.cpp:8513-8515`).
pub(crate) fn write_plate_imex_head_filament_map(
    metadata: &mut Vec<Metadata>,
    value: Option<&str>,
) {
    metadata.retain(|item| item.key != "imex_head_filament_map");
    if let Some(value) = value.filter(|map| !map.is_empty()) {
        metadata.push(Metadata {
            key: "imex_head_filament_map".to_owned(),
            value: value.to_owned(),
        });
    }
}

/// Writes or erases a plate's `bed_type` metadata (`bbs_3mf.cpp:8440-8446`).
pub(crate) fn write_plate_bed_type(metadata: &mut Vec<Metadata>, value: Option<ProjectBedType>) {
    metadata.retain(|item| item.key != "bed_type");
    if let Some(value) = value.filter(|value| !matches!(value, ProjectBedType::DefaultPlate)) {
        metadata.push(Metadata {
            key: "bed_type".to_owned(),
            value: value.as_str().to_owned(),
        });
    }
}

/// Writes or erases a plate's `print_sequence` metadata (`bbs_3mf.cpp:8448-8451`).
pub(crate) fn write_plate_print_sequence(
    metadata: &mut Vec<Metadata>,
    value: Option<ProcessPrintSequence>,
) {
    metadata.retain(|item| item.key != "print_sequence");
    if let Some(value) = value {
        metadata.push(Metadata {
            key: "print_sequence".to_owned(),
            value: match value {
                ProcessPrintSequence::ByLayer => "by layer",
                ProcessPrintSequence::ByObject => "by object",
            }
            .to_owned(),
        });
    }
}

pub(crate) fn write_plate_spiral_mode(metadata: &mut Vec<Metadata>, value: Option<bool>) {
    metadata.retain(|item| item.key != "spiral_mode");
    if let Some(value) = value {
        metadata.push(Metadata {
            key: "spiral_mode".to_owned(),
            value: if value { "true" } else { "false" }.to_owned(),
        });
    }
}

/// The loaded plate's own `skirt_start_angle` (`bbs_3mf.cpp:4668-4675`):
/// only a parsed prefix within [-180, 180] is accepted.
pub(crate) fn parse_plate_skirt_start_angle(value: &str) -> Option<f64> {
    let (angle, parsed) = crate::project::string_to_double_decimal_point(value);
    (parsed > 0 && (-180.0..=180.0).contains(&angle)).then_some(angle)
}

/// The loaded plate's own `skirt_start_angle` metadata, last one wins.
pub(crate) fn own_skirt_start_angle(metadata: &[Metadata]) -> Option<f64> {
    metadata
        .iter()
        .rev()
        .filter(|item| item.key == "skirt_start_angle")
        .find_map(|item| parse_plate_skirt_start_angle(&item.value))
}

/// The loaded plate's own map mode (`PartPlate.cpp:264,5782–5788`) and map.
/// The importer clamps saved map entries to `>= 1` (`bbs_3mf.cpp:4684–4693`).
pub(super) fn own_filament_map(
    metadata: &[Metadata],
) -> (Option<ProjectFilamentMapMode>, Vec<i32>) {
    let (mut mode, mut map) = (Some(ProjectFilamentMapMode::AutoForFlush), Vec::new());
    for item in metadata {
        match item.key.as_str() {
            "filament_map_mode" => mode = parse_map_mode(&item.value).or(mode),
            "filament_maps" | "filament_map" => {
                if let Some(values) = parse_plate_filament_map(&item.value) {
                    map = values;
                }
            }
            _ => {}
        }
    }
    (mode, map)
}

/// The plate's own `imex_parallel_mode` (`bbs_3mf.cpp:4668-4669`, which also takes the attribute's
/// name from before the IMEX rename, `:381-385`); the last one stored wins.
pub(crate) fn own_imex_mode(metadata: &[Metadata]) -> Option<&str> {
    metadata
        .iter()
        .rfind(|item| {
            matches!(
                item.key.as_str(),
                "imex_parallel_mode" | "ixex_parallel_mode"
            )
        })
        .map(|item| item.value.as_str())
}

/// The plate's own `imex_head_filament_map` (`bbs_3mf.cpp:4678-4680`), last one stored wins.
pub(crate) fn own_imex_head_filament_map(metadata: &[Metadata]) -> Option<&str> {
    metadata
        .iter()
        .rfind(|item| item.key == "imex_head_filament_map")
        .map(|item| item.value.as_str())
}

/// The plate's `locked` attribute (`bbs_3mf.cpp:4639`), read with `std::boolalpha`.
pub(super) fn own_locked(metadata: &[Metadata]) -> bool {
    metadata
        .iter()
        .rfind(|item| item.key == "locked")
        .is_some_and(|item| item.value.trim_ascii_start().starts_with("true"))
}

/// Writes a plate's live `locked` metadata (`bbs_3mf.cpp:8445`).
pub(crate) fn write_plate_locked(metadata: &mut Vec<Metadata>, locked: bool) {
    metadata.retain(|item| item.key != "locked");
    metadata.push(Metadata {
        key: "locked".to_owned(),
        value: if locked { "true" } else { "false" }.to_owned(),
    });
}

/// The plate's `filament_map_mode` as the archive writer emits it
/// (`bbs_3mf.cpp:8507-8510`): the `PartPlate::init` default
/// (`PartPlate.cpp:264`), replaced by each stored value except legacy
/// "Auto"; a name `from_string` rejects stores the default
/// (`bbs_3mf.cpp:4674-4682`).
pub(super) fn own_map_mode(metadata: &[Metadata]) -> ProjectFilamentMapMode {
    metadata
        .iter()
        .rfind(|item| item.key == "filament_map_mode" && item.value != "Auto")
        .and_then(|item| {
            ProjectFilamentMapMode::deserialize(StrDeserializer::<serde::de::value::Error>::new(
                &item.value,
            ))
            .ok()
        })
        .unwrap_or(ProjectFilamentMapMode::AutoForFlush)
}

fn parse_map_mode(value: &str) -> Option<ProjectFilamentMapMode> {
    match value.trim() {
        "Auto For Flush" | "Auto" => Some(ProjectFilamentMapMode::AutoForFlush),
        "Auto For Match" => Some(ProjectFilamentMapMode::AutoForMatch),
        "Manual" => Some(ProjectFilamentMapMode::Manual),
        "Nozzle Manual" => Some(ProjectFilamentMapMode::NozzleManual),
        _ => None,
    }
}

pub(crate) fn parse_bed_type(value: &str) -> Option<ProjectBedType> {
    match value {
        "Supertack Plate" | "SuperTack Plate" => Some(ProjectBedType::SupertackPlate),
        "Cool Plate" => Some(ProjectBedType::CoolPlate),
        "Engineering Plate" => Some(ProjectBedType::EngineeringPlate),
        "High Temp Plate" => Some(ProjectBedType::HighTempPlate),
        "Textured PEI Plate" => Some(ProjectBedType::TexturedPeiPlate),
        "Textured Cool Plate" => Some(ProjectBedType::TexturedCoolPlate),
        _ => None,
    }
}

fn parse_print_sequence(value: &str) -> Option<ProcessPrintSequence> {
    match value.trim() {
        "by layer" | "by default" => Some(ProcessPrintSequence::ByLayer),
        "by object" => Some(ProcessPrintSequence::ByObject),
        _ => None,
    }
}

pub(super) fn parse_plate_filament_map(value: &str) -> Option<Vec<i32>> {
    let mut map = parse_int_list(value)?;
    // bbs_3mf.cpp:4687 clamps each entry to at least 1.
    for entry in &mut map {
        *entry = (*entry).max(1);
    }
    Some(map)
}

pub(super) fn parse_plate_volume_map(value: &str) -> Option<Vec<i32>> {
    let mut map = parse_int_list(value)?;
    // bbs_3mf.cpp:4703 clamps entries above High Flow to Standard.
    for entry in &mut map {
        if *entry > 1 {
            *entry = 0;
        }
    }
    Some(map)
}

pub(super) fn parse_int_list(value: &str) -> Option<Vec<i32>> {
    let trimmed = value.trim().trim_matches(['[', ']']);
    if trimmed.is_empty() {
        return Some(Vec::new());
    }
    // Upstream parses plate lists with `get_vector_from_string`
    // (stringstream `>>` — all ASCII whitespace incl. embedded `&#10;`
    // newlines, `bbs_3mf.cpp:4359-4366`); commas are tolerated.
    trimmed
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|entry| !entry.trim().is_empty())
        .map(|entry| entry.trim().parse::<i32>().ok())
        .collect()
}

/// `std::istringstream(value) >> std::boolalpha >> bool` (`bbs_3mf.cpp:4663-4667`):
/// leading whitespace is skipped; only the lowercase prefix `true` succeeds, every other
/// value (including `1`, `True`, `TRUE`, `yes`, empty) leaves the initial `false`.
fn parse_plate_spiral_mode(value: &str) -> bool {
    value.trim_start().starts_with("true")
}
