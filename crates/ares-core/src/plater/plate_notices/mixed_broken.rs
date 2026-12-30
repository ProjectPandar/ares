//! `Sidebar::update_mixed_filament_list` (`Plater.cpp:4346-4421`) mixed-slot
//! integrity and type-consistency checks (`FilamentMixer.cpp:493-518,584-613`)
//! and `Sidebar::has_broken_mixed_filament(plate)` (`Plater.cpp:4888-4961`).

use std::collections::BTreeSet;

use super::super::plate_list::{OutsideInputs, PlateList};
use crate::options::effective_filament_type;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{
    Project, ProjectSettings, ProjectVolume, ProjectVolumeType, SliceError, filament_mixer,
};

pub(super) const TEXT: &str =
    "Mixed filament has invalid or mismatched components. Please re-edit affected entries.";

pub(super) struct Input<'a> {
    pub(super) scene: &'a Project,
    pub(super) settings: &'a ProjectSettings,
    pub(super) project_config: &'a DynamicPrintConfig,
    pub(super) plate_list: &'a PlateList,
    pub(super) outside: OutsideInputs<'a>,
}

pub(super) fn check(input: Input<'_>) -> Result<(Option<String>, bool), SliceError> {
    let mixed = input.project_config.option("filament_is_mixed");
    let is_mixed = mixed.bools();
    let physical = is_mixed
        .len()
        .saturating_sub(is_mixed.iter().filter(|&&flag| flag).count());
    if physical < 2 || !is_mixed.iter().any(|&flag| flag) {
        return Ok((None, false));
    }
    let components = input.project_config.option("filament_mixed_components");
    let components = components.strings();
    let mut broken = filament_mixer::check_mixed_filament_integrity(is_mixed, components, physical);
    let types = &input.settings.filament.gcode.filament_type.0;
    let supports = &input.settings.filament.gcode.filament_is_support.0;
    let ids = &input.settings.project.gcode.filament_ids.0;
    let physical_types: Vec<String> = (0..physical)
        .map(|slot| {
            let raw_type = types
                .get(slot)
                .or_else(|| types.first())
                .cloned()
                .unwrap_or_default();
            let support = supports
                .get(slot)
                .or_else(|| supports.first())
                .is_some_and(|value| value.0);
            let filament_id = ids.get(slot).or_else(|| ids.first()).map(String::as_str);
            let kind = effective_filament_type(filament_id, &raw_type, support).value;
            if kind.is_empty() {
                "PLA".to_owned()
            } else {
                kind
            }
        })
        .collect();
    broken.extend(filament_mixer::check_mixed_filament_type_consistency(
        is_mixed,
        components,
        &physical_types,
    ));
    broken.sort_unstable();
    broken.dedup();
    if broken.is_empty() {
        return Ok((None, false));
    }
    let notice = Some(TEXT.to_owned());
    let broken_slots: BTreeSet<i32> = broken.iter().map(|slot| *slot as i32 + 1).collect();
    for (object_index, object) in input.scene.objects().iter().enumerate() {
        if !input
            .plate_list
            .contains_totally(0, (object_index, 0), input.outside)?
        {
            continue;
        }
        let object_filament = object.filament().unwrap_or(1);
        if broken_slots.contains(&object_filament) {
            return Ok((notice, true));
        }
        for volume in object.volumes() {
            let volume_filament = volume.filament().unwrap_or(object_filament);
            if broken_slots.contains(&volume_filament) {
                return Ok((notice, true));
            }
            if painted_uses_broken(volume, &broken_slots) {
                return Ok((notice, true));
            }
        }
        for range in object.layer_config_ranges() {
            if let Some(extruder) = range.region_overrides().extruder
                && extruder.0 > 0
                && broken_slots.contains(&extruder.0)
            {
                return Ok((notice, true));
            }
        }
    }
    Ok((notice, false))
}

fn painted_uses_broken(volume: &ProjectVolume, broken_slots: &BTreeSet<i32>) -> bool {
    if volume.volume_type() != ProjectVolumeType::ModelPart {
        return false;
    }
    let used = volume.mesh().mmu_segmentation_facets.used_states();
    broken_slots.iter().any(|slot| {
        usize::try_from(*slot)
            .ok()
            .is_some_and(|slot| used.get(slot).copied().unwrap_or(false))
    })
}
