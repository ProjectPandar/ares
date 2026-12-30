//! `PartPlate::check_compatible_of_nozzle_and_filament` (`PartPlate.cpp:3890-3970`)
//! with `Print::get_incompatible_filaments_by_nozzle` (`Print.cpp:4692-4731`).

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

use serde::Deserialize;

use crate::{NozzleVolumeType, ProjectSettings};

const NOZZLE_INCOMPATIBLES: &str =
    include_str!("../../../../../OrcaSlicer/resources/info/nozzle_incompatibles.json");

#[derive(Deserialize)]
struct Table {
    incompatible_nozzles: BTreeMap<String, BTreeMap<String, Vec<String>>>,
}

static TABLE: LazyLock<BTreeMap<String, BTreeMap<String, Vec<String>>>> = LazyLock::new(|| {
    serde_json::from_str::<Table>(NOZZLE_INCOMPATIBLES)
        .map(|table| table.incompatible_nozzles)
        .unwrap_or_default()
});

fn volume_type_name(volume_type: NozzleVolumeType) -> &'static str {
    match volume_type {
        NozzleVolumeType::Standard => "Standard",
        NozzleVolumeType::HighFlow => "High Flow",
        NozzleVolumeType::Hybrid => "Hybrid",
        NozzleVolumeType::TpuHighFlow => "TPU High Flow",
        NozzleVolumeType::E3dHighFlow => "E3D High Flow",
        NozzleVolumeType::ExtraHighFlow => "Extra High Flow",
    }
}

fn volume_type_order(volume_type: NozzleVolumeType) -> i32 {
    match volume_type {
        NozzleVolumeType::Standard => 0,
        NozzleVolumeType::HighFlow => 1,
        NozzleVolumeType::Hybrid => 2,
        NozzleVolumeType::TpuHighFlow => 3,
        NozzleVolumeType::E3dHighFlow => 5,
        NozzleVolumeType::ExtraHighFlow => 6,
    }
}

fn incompatible_filaments(diameter: &str, volume_type: Option<NozzleVolumeType>) -> Vec<String> {
    if let Some(volume_type) = volume_type {
        return TABLE
            .get(volume_type_name(volume_type))
            .and_then(|diameters| diameters.get(diameter))
            .cloned()
            .unwrap_or_default();
    }
    let mut result = Vec::new();
    for diameters in TABLE.values() {
        if let Some(filaments) = diameters.get(diameter) {
            result.extend(filaments.iter().cloned());
        }
    }
    result
}

fn filament_alias(preset_name: &str) -> &str {
    let alias = preset_name.split('@').next().unwrap_or(preset_name);
    alias.trim()
}

fn nozzle_message(diameter: f32, volume_type: NozzleVolumeType) -> String {
    format!("{diameter:.1}mm {} nozzle", volume_type_name(volume_type))
}

pub(super) fn check(settings: &ProjectSettings) -> Option<String> {
    let diameter = settings
        .project
        .print
        .nozzle_diameter
        .0
        .first()
        .map_or(0.4, |value| value.0) as f32;
    let diameter_text = format!("{diameter:.1}");
    let mut volume_types: BTreeMap<i32, NozzleVolumeType> = BTreeMap::new();
    let configured = &settings.project.gcode.nozzle_volume_type.0;
    if configured.is_empty() {
        volume_types.insert(0, NozzleVolumeType::Standard);
    } else {
        for &volume_type in configured {
            volume_types.insert(volume_type_order(volume_type), volume_type);
        }
    }
    let aliases: BTreeSet<String> = settings
        .project
        .preset
        .filament_settings_id
        .0
        .iter()
        .map(|name| filament_alias(name).to_owned())
        .collect();
    let mut incompatible: BTreeMap<i32, (NozzleVolumeType, BTreeSet<String>)> = BTreeMap::new();
    for (order, volume_type) in volume_types {
        let listed = incompatible_filaments(&diameter_text, Some(volume_type));
        let selected: BTreeSet<String> = aliases
            .iter()
            .filter(|alias| listed.contains(alias))
            .cloned()
            .collect();
        if !selected.is_empty() {
            incompatible.insert(order, (volume_type, selected));
        }
    }
    if incompatible.is_empty() {
        return None;
    }
    if incompatible.len() == 1 {
        let (volume_type, selected) = incompatible.into_values().next().expect("one entry");
        let plural = if selected.len() == 1 {
            "filament"
        } else {
            "filaments"
        };
        let names = selected.into_iter().collect::<Vec<_>>().join(",");
        return Some(format!(
            "It is not recommended to print the following {plural} with {}: {names}\n",
            nozzle_message(diameter, volume_type)
        ));
    }
    let mut message =
        "It is not recommended to use the following nozzle and filament combinations:\n".to_owned();
    for (volume_type, selected) in incompatible.into_values() {
        let names = selected.into_iter().collect::<Vec<_>>().join(",");
        message.push_str(&format!(
            "{} with {names}\n",
            nozzle_message(diameter, volume_type)
        ));
    }
    Some(message)
}
