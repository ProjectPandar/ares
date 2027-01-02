//! `PartPlate::check_compatible_of_nozzle_and_filament` (`PartPlate.cpp:3890-3970`)
//! with `Print::get_incompatible_filaments_by_nozzle` (`Print.cpp:4692-4731`).

use std::collections::{BTreeMap, BTreeSet};

use crate::options::nozzle_types::volume_name;
use crate::{NozzleVolumeType, ProjectSettings};

type FilamentList = &'static [&'static str];
type DiameterTable = &'static [(&'static str, FilamentList)];
type VolumeTable = &'static [(&'static str, DiameterTable)];

/// Source: `OrcaSlicer/resources/info/nozzle_incompatibles.json` (OrcaSlicer 2.5.5).
const INCOMPATIBLE_NOZZLES: VolumeTable = &[
    (
        "Standard",
        &[
            (
                "0.2",
                &[
                    "Bambu PLA Marble",
                    "Bambu PLA Sparkle",
                    "Bambu PLA Wood",
                    "Bambu PLA Galaxy",
                    "Bambu PETG Translucent",
                ],
            ),
            ("0.4", &[]),
            (
                "0.6",
                &[
                    "Bambu PLA Silk+",
                    "Bambu PLA Silk",
                    "Bambu PLA Aero",
                    "Bambu ASA-Aero",
                ],
            ),
            (
                "0.8",
                &[
                    "Bambu PLA Silk+",
                    "Bambu PLA Silk",
                    "Bambu PLA Aero",
                    "Bambu ASA-Aero",
                ],
            ),
        ],
    ),
    (
        "High Flow",
        &[
            (
                "0.4",
                &[
                    "Bambu PLA-CF",
                    "Bambu PETG-CF",
                    "Bambu ASA-CF",
                    "Bambu PAHT-CF",
                    "Bambu PET-CF",
                    "Bambu PA6-CF",
                    "Bambu PA6-GF",
                    "Bambu PPA-CF",
                    "Bambu PPS-CF",
                ],
            ),
            ("0.6", &[]),
            ("0.8", &[]),
        ],
    ),
];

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

fn incompatible_filaments(
    diameter: &str,
    volume_type: NozzleVolumeType,
) -> &'static [&'static str] {
    let name = volume_name(volume_type);
    INCOMPATIBLE_NOZZLES
        .iter()
        .find(|(volume, _)| *volume == name)
        .and_then(|(_, diameters)| {
            diameters
                .iter()
                .find(|(listed_diameter, _)| *listed_diameter == diameter)
        })
        .map_or(&[], |(_, filaments)| *filaments)
}

/// `Print::get_incompatible_filaments_by_nozzle` for one nozzle diameter and
/// volume type.
pub fn incompatible_filaments_by_nozzle(
    nozzle_diameter: f32,
    volume_type: NozzleVolumeType,
) -> Vec<&'static str> {
    incompatible_filaments(&format!("{nozzle_diameter:.1}"), volume_type).to_vec()
}

fn filament_alias(preset_name: &str) -> &str {
    let alias = preset_name.split('@').next().unwrap_or(preset_name);
    alias.trim_matches(' ')
}

fn nozzle_message(diameter: f32, volume_type: NozzleVolumeType) -> String {
    format!("{diameter:.1}mm {} nozzle", volume_name(volume_type))
}

pub(super) fn check(settings: &ProjectSettings) -> Option<String> {
    let diameter = settings.project.print.nozzle_diameter.0[0].0 as f32;
    let diameter_text = format!("{diameter:.1}");
    let mut volume_types: BTreeMap<i32, NozzleVolumeType> = BTreeMap::new();
    for &volume_type in &settings.project.gcode.nozzle_volume_type.0 {
        volume_types.insert(volume_type_order(volume_type), volume_type);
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
        let listed = incompatible_filaments(&diameter_text, volume_type);
        let selected: BTreeSet<String> = aliases
            .iter()
            .filter(|alias| listed.contains(&alias.as_str()))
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
