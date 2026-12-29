/// One loaded plate on the unsliced saved route: its model instances as
/// (object index, instance ordinal, identify ID) triples in loaded order
/// — the sliced route's record shape (`sliced/records.rs`) — plus the
/// plate metadata the writer copies back (`bbs_3mf.cpp:8438-8449`;
/// per-instance records at `:8575-8605`).
pub(super) struct SavedPlate {
    pub(super) instances: Vec<(usize, u32, u32)>,
    pub(super) bed_type: Option<String>,
    pub(super) print_sequence: Option<String>,
    pub(super) name: String,
    pub(super) locked: bool,
    pub(super) maps: super::PlateMaps,
    pub(super) options: PlateOptions,
    pub(super) map_mode: crate::ProjectFilamentMapMode,
}

impl SavedPlate {
    pub(super) fn plain(instances: Vec<(usize, u32, u32)>) -> Self {
        Self::from_metadata(instances, &[])
    }

    pub(super) fn from_metadata(
        instances: Vec<(usize, u32, u32)>,
        metadata: &[crate::project::model_settings::Metadata],
    ) -> Self {
        Self {
            instances,
            bed_type: own_bed_type(metadata).map(|bed| bed.as_str().to_owned()),
            print_sequence: own_print_sequence(metadata).map(print_sequence_label),
            name: metadata
                .iter()
                .rfind(|item| item.key == "plater_name")
                .map_or_else(String::new, |item| item.value.clone()),
            locked: crate::project::plate_config::own_locked(metadata),
            maps: super::saved_presets::plate_maps(metadata),
            options: plate_options(metadata),
            map_mode: crate::project::plate_config::own_map_mode(metadata),
        }
    }
}

pub(super) type PlateOptions = Vec<(&'static str, String)>;

// bbs_3mf.cpp:4654–4673,8456–8504 writes only the plate's own options, including explicit zeros.
pub(super) fn plate_options(metadata: &[crate::project::model_settings::Metadata]) -> PlateOptions {
    use crate::project::plate_config::{
        own_imex_mode, own_skirt_start_angle, own_spiral_mode, parse_int_list,
    };

    let value = |key: &str| {
        metadata
            .iter()
            .rfind(|m| m.key == key)
            .map(|m| m.value.as_str())
    };
    let mut options = Vec::new();
    for key in ["first_layer_print_sequence", "other_layers_print_sequence"] {
        if let Some(sequence) = value(key).and_then(parse_int_list) {
            options.push((key, super::map_values(&sequence)));
        }
    }
    let count = "other_layers_print_sequence_nums";
    if let Some(n) = value(count).and_then(|s| s.trim().parse::<i32>().ok()) {
        options.push((count, n.to_string()));
    }
    if let Some(vase) = own_spiral_mode(metadata) {
        options.push((
            "spiral_mode",
            if vase { "true" } else { "false" }.to_owned(),
        ));
    }
    if let Some(angle) = own_skirt_start_angle(metadata) {
        options.push(("skirt_start_angle", crate::options::format_number(angle)));
    }
    if let Some(mode) = own_imex_mode(metadata).filter(|v| !v.is_empty() && *v != "primary") {
        options.push(("imex_parallel_mode", mode.to_owned()));
    }
    if let Some(map) = value("imex_head_filament_map").filter(|s| !s.is_empty()) {
        options.push(("imex_head_filament_map", map.to_owned()));
    }
    options
}

/// One loaded plate's effective settings for the sliced writers,
/// computed once from the loaded plate records keyed by `plater_id`
/// (the lookup `saved_presets.rs` uses for the unsliced route) with
/// the project values as fallbacks.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct EffectivePlate {
    pub(super) plate_id: u32,
    pub(super) name: String,
    pub(super) locked: bool,
    pub(super) map_mode: crate::ProjectFilamentMapMode,
    pub(super) maps: super::PlateMaps,
    pub(super) options: PlateOptions,
    pub(super) manual_head: bool,
    pub(super) manual_volume: bool,
    /// Wire `bed_type`, present only when the plate record carries the key.
    pub(super) bed_type: Option<String>,
    /// Wire `print_sequence`, present only when the plate record carries the key.
    pub(super) print_sequence: Option<String>,
    /// `plate_N.json` bed type: the plate value resolved against the
    /// project `curr_bed_type` (`OrcaSlicer.cpp:7994-8005`).
    pub(super) json_bed_type: &'static str,
    /// `obj_to_instance_set` as (object, instance, identify id) of the exported model
    /// (`PartPlate.cpp:8450-8454`), stored for sliced and unsliced plates.
    pub(super) instances: Vec<(usize, u32, u32)>,
}

impl EffectivePlate {
    pub(super) fn for_project(
        project: &crate::Project,
        overrides: &crate::ConfigOverrides,
    ) -> Vec<Self> {
        use crate::project::plate_config::{own_locked, own_map_mode, supports_multi_nozzle};
        let cli = overrides.cli_filament_maps.as_ref();
        let manual_head = cli.is_some_and(|(_, maps)| maps.extruders.is_some());
        let manual_volume = cli.is_some_and(|(selected, _)| *selected)
            && supports_multi_nozzle(&project.documents().project_settings_raw);
        let settings = project.settings();
        let global_bed = settings.project.print.curr_bed_type;
        let records = &project.documents().model_settings.plates;
        project
            .plates()
            .iter()
            .map(|plate| {
                let metadata = plate_record(records, plate.id());
                let own_bed = metadata.and_then(|record| own_bed_type(&record.metadata));
                let own_seq = metadata.and_then(|record| own_print_sequence(&record.metadata));
                EffectivePlate {
                    plate_id: plate.id(),
                    name: metadata
                        .and_then(|record| record.metadata.iter().rfind(|m| m.key == "plater_name"))
                        .map_or_else(String::new, |m| m.value.clone()),
                    locked: metadata.is_some_and(|record| own_locked(&record.metadata)),
                    map_mode: own_map_mode(metadata.map_or(&[], |p| p.metadata.as_slice())),
                    maps: metadata
                        .map(|p| super::saved_presets::plate_maps(&p.metadata))
                        .unwrap_or_default(),
                    options: metadata
                        .map(|p| plate_options(&p.metadata))
                        .unwrap_or_default(),
                    manual_head,
                    manual_volume,
                    bed_type: own_bed.map(|bed| bed.as_str().to_owned()),
                    print_sequence: own_seq.map(print_sequence_label),
                    json_bed_type: json_bed_type(own_bed.unwrap_or(global_bed).resolve(global_bed)),
                    instances: Vec::new(),
                }
            })
            .collect()
    }

    pub(super) fn find(plates: &[Self], plate_id: u32) -> Option<&Self> {
        plates.iter().find(|plate| plate.plate_id == plate_id)
    }
}

/// The loaded plate record for `plate_id`, keyed by its `plater_id`
/// metadata (the lookup `saved_presets.rs` uses).
pub(super) fn plate_record(
    records: &[crate::project::model_settings::PlateSettings],
    plate_id: u32,
) -> Option<&crate::project::model_settings::PlateSettings> {
    records
        .iter()
        .find(|record| self::plate_id(record) == Some(plate_id))
}

pub(super) fn plate_id(record: &crate::project::model_settings::PlateSettings) -> Option<u32> {
    record
        .metadata
        .iter()
        .filter(|item| item.key == "plater_id")
        .find_map(|item| item.value.trim().parse().ok())
}

/// A present plate `bed_type` key resolves through the loader defaults
/// (`bbs_3mf.cpp:4643-4646`): unparseable values read as Cool Plate.
fn own_bed_type(
    metadata: &[crate::project::model_settings::Metadata],
) -> Option<crate::ProjectBedType> {
    metadata
        .iter()
        .rev()
        .find_map(|item| match item.key.as_str() {
            "bed_type" => Some(
                crate::project::plate_config::parse_bed_type(&item.value)
                    .unwrap_or(crate::ProjectBedType::CoolPlate),
            ),
            _ => None,
        })
}

/// A present plate `print_sequence` key resolves through the loader
/// defaults (`bbs_3mf.cpp:4650-4652`): anything but `by object`
/// reads as by layer.
fn own_print_sequence(
    metadata: &[crate::project::model_settings::Metadata],
) -> Option<crate::ProcessPrintSequence> {
    metadata
        .iter()
        .rev()
        .find_map(|item| match item.key.as_str() {
            "print_sequence" => Some(if item.value.trim() == "by object" {
                crate::ProcessPrintSequence::ByObject
            } else {
                crate::ProcessPrintSequence::ByLayer
            }),
            _ => None,
        })
}

fn print_sequence_label(sequence: crate::ProcessPrintSequence) -> String {
    match sequence {
        crate::ProcessPrintSequence::ByObject => "by object",
        crate::ProcessPrintSequence::ByLayer => "by layer",
    }
    .to_owned()
}

/// `bed_type_to_gcode_string` (`PrintConfig.hpp:702-730`).
pub(crate) fn json_bed_type(bed_type: crate::ProjectBedType) -> &'static str {
    match bed_type {
        crate::ProjectBedType::SupertackPlate => "supertack_plate",
        crate::ProjectBedType::CoolPlate => "cool_plate",
        crate::ProjectBedType::TexturedCoolPlate => "textured_cool_plate",
        crate::ProjectBedType::EngineeringPlate => "eng_plate",
        crate::ProjectBedType::HighTempPlate => "hot_plate",
        crate::ProjectBedType::TexturedPeiPlate => "textured_plate",
        crate::ProjectBedType::DefaultPlate => "unknown",
    }
}
