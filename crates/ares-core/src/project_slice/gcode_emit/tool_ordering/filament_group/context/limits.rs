use crate::ProjectSettings;
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::project_slice::gcode_emit::wipe_tower_estimate::parse_mixed_components;
use std::collections::{BTreeMap, BTreeSet};

// FilamentMixer.cpp:615–634 replaces virtual slots with their declared components.
pub(super) fn expand_mixed_geometric_limits(
    geometric: &mut [BTreeSet<usize>],
    flags: &[bool],
    raw: &ProjectSettingsRaw,
) {
    let Some(components) = raw.get("filament_mixed_components") else {
        return;
    };
    for limits in geometric {
        let mut expanded = BTreeSet::new();
        for id in std::mem::take(limits) {
            let components = (flags.get(id) == Some(&true))
                .then(|| components.element(id).and_then(RawConfigValue::token))
                .flatten();
            if let Some(wire) = components {
                expanded.extend(
                    parse_mixed_components(&wire)
                        .into_iter()
                        .filter_map(|id| id.checked_sub(1).map(|id| id as usize)),
                );
            } else {
                expanded.insert(id);
            }
        }
        *limits = expanded;
    }
}

pub(super) fn declaration_limits(
    settings: &ProjectSettings,
    checkpoint: &ProjectSettings,
    used: &[usize],
    total: usize,
) -> Vec<BTreeSet<i32>> {
    let declarations = &checkpoint.filament.gcode;
    let mut declared = BTreeMap::<usize, BTreeSet<i32>>::new();
    for (index, variant) in declarations.filament_extruder_variant.0.iter().enumerate() {
        if let Some(volume) = volume_type(variant) {
            let id = checkpoint
                .project
                .preset
                .filament_self_index
                .0
                .get(index)
                .map_or(1, |v| v.0) as usize
                - 1;
            declared.entry(id).or_default().insert(volume);
        }
    }
    let mut volume_limits = vec![BTreeSet::new(); total];
    for (id, allowed) in declared {
        if !used.contains(&id) {
            continue;
        }
        for volume in &settings.printer.gcode.printer_extruder_variant.0 {
            if let Some(volume) = volume_type(volume)
                && !allowed.contains(&volume)
            {
                volume_limits[id].insert(volume);
            }
        }
    }
    volume_limits
}

pub(super) fn remove_intersection(sets: &mut [BTreeSet<usize>; 2]) {
    let common = sets[0].intersection(&sets[1]).copied().collect::<Vec<_>>();
    for id in common {
        sets[0].remove(&id);
        sets[1].remove(&id);
    }
}

// PrintConfig.cpp:912–935: strip an extruder-type prefix and parse the remaining volume.
fn volume_type(variant: &str) -> Option<i32> {
    ["Direct Drive", "Bowden"].into_iter().find_map(|prefix| {
        variant.find(prefix).and_then(|position| {
            let mut volume = variant.to_owned();
            volume.replace_range(position..position + prefix.len(), "");
            match volume.trim() {
                "Standard" => Some(0),
                "High Flow" => Some(1),
                "TPU High Flow" => Some(3),
                "E3D High Flow" => Some(5),
                "Extra High Flow" => Some(6),
                _ => None,
            }
        })
    })
}
