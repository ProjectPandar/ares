use super::super::{Nullable, OrcaInt, ProjectSettings};
use crate::{SliceError, project::raw_settings::ProjectSettingsRaw};

const ENABLE_FILAMENT_LONG_RETRACTION: i32 = 2;

#[derive(Clone, Copy)]
enum FallbackMap<'a> {
    FilamentMap(&'a [OrcaInt]),
    MachineSlots(&'a [usize]),
}

macro_rules! overlay {
    ($machine:expr, $filament:expr, $map:expr, $raw:expr, $key:literal) => {
        if $raw.contains_key($key) {
            apply_nullable(&mut $machine.0, $filament, $map);
        }
    };
}

pub(super) fn apply(
    runtime: &mut ProjectSettings,
    full: &ProjectSettings,
    raw: &ProjectSettingsRaw,
) -> Result<(), SliceError> {
    let slots = machine_slots(full, raw);
    apply_mapped(runtime, full, raw, FallbackMap::MachineSlots(&slots))
}

fn machine_slots(full: &ProjectSettings, raw: &ProjectSettingsRaw) -> Vec<usize> {
    use crate::options::project_variants::{NozzleInventory, volume_variant};
    use crate::options::project_variants::{canonical_variant, get_index_for_extruder};
    let map = &full.project.gcode.filament_map.0;
    let extruders = &full.printer.gcode.extruder_type.0;
    let volumes = &full.project.gcode.nozzle_volume_type.0;
    let (Some(first_extruder), Some(first_volume)) = (extruders.first(), volumes.first()) else {
        return map.iter().map(|id| (id.0 - 1) as usize).collect();
    };
    let concrete =
        NozzleInventory::read(raw).has_extra_volumes(full.project.print.nozzle_diameter.0.len());
    map.iter()
        .enumerate()
        .map(|(filament, id)| {
            let physical = (id.0 - 1) as usize;
            let extruder = extruders.get(physical).unwrap_or(first_extruder);
            let variant = if concrete
                && let Some(volume) = full.project.gcode.filament_volume_map.0.get(filament)
            {
                volume_variant(*extruder, volume.0)
            } else {
                canonical_variant(*extruder, *volumes.get(physical).unwrap_or(first_volume))
            };
            get_index_for_extruder(
                (id.0, &variant),
                Some(&full.process.region.print_extruder_id.0),
                &full.process.region.print_extruder_variant.0,
                &full.printer.remaining.extruder_variant_list.0,
                1,
            )
            .unwrap_or(physical)
        })
        .collect()
}

pub(super) fn apply_with_slots(
    runtime: &mut ProjectSettings,
    full: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    slot_machine_indices: &[usize],
) -> Result<(), SliceError> {
    apply_mapped(
        runtime,
        full,
        raw,
        FallbackMap::MachineSlots(slot_machine_indices),
    )
}

fn apply_mapped(
    runtime: &mut ProjectSettings,
    full: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    map: FallbackMap<'_>,
) -> Result<(), SliceError> {
    let overrides = &full.filament.retract_overrides;

    // `PrintApply.cpp:306-318`, `Print.cpp:4739-4744,4866-4871`: `apply_override`
    // only runs when `filament_<key>` exists in `DynamicPrintConfig`; absent keys
    // leave the machine vector uncollapsed.
    overlay!(
        runtime.project.gcode.deretraction_speed,
        &overrides.filament_deretraction_speed,
        map,
        raw,
        "filament_deretraction_speed"
    );
    overlay!(
        runtime.project.gcode.retract_after_wipe,
        &overrides.filament_retract_after_wipe,
        map,
        raw,
        "filament_retract_after_wipe"
    );
    if raw.contains_key("filament_long_retractions_when_cut") {
        if full.printer.gcode.enable_long_retraction_when_cut.0 == ENABLE_FILAMENT_LONG_RETRACTION {
            apply_nullable(
                &mut runtime.printer.gcode.long_retractions_when_cut.0,
                &overrides.filament_long_retractions_when_cut,
                map,
            );
        } else {
            let nil_overrides =
                vec![Nullable::Nil; overrides.filament_long_retractions_when_cut.len()];
            apply_nullable(
                &mut runtime.printer.gcode.long_retractions_when_cut.0,
                &nil_overrides,
                map,
            );
        }
    }
    overlay!(
        runtime.project.gcode.retract_before_wipe,
        &overrides.filament_retract_before_wipe,
        map,
        raw,
        "filament_retract_before_wipe"
    );
    overlay!(
        runtime.project.gcode.retract_lift_above,
        &overrides.filament_retract_lift_above,
        map,
        raw,
        "filament_retract_lift_above"
    );
    overlay!(
        runtime.project.gcode.retract_lift_below,
        &overrides.filament_retract_lift_below,
        map,
        raw,
        "filament_retract_lift_below"
    );
    overlay!(
        runtime.printer.gcode.retract_lift_enforce,
        &overrides.filament_retract_lift_enforce,
        map,
        raw,
        "filament_retract_lift_enforce"
    );
    overlay!(
        runtime.project.gcode.retract_restart_extra,
        &overrides.filament_retract_restart_extra,
        map,
        raw,
        "filament_retract_restart_extra"
    );
    overlay!(
        runtime.project.gcode.retract_length_toolchange,
        &overrides.filament_retract_length_toolchange,
        map,
        raw,
        "filament_retract_length_toolchange"
    );
    overlay!(
        runtime.project.gcode.retract_restart_extra_toolchange,
        &overrides.filament_retract_restart_extra_toolchange,
        map,
        raw,
        "filament_retract_restart_extra_toolchange"
    );
    // `normalize_fdm_1` materializes `filament_retract_when_changing_layer`
    // via `opt(..., true)` under `spiral_mode` (`PrintConfig.cpp:10460`).
    if raw.contains_key("filament_retract_when_changing_layer") || full.process.print.spiral_mode.0
    {
        apply_nullable(
            &mut runtime.project.print.retract_when_changing_layer.0,
            &overrides.filament_retract_when_changing_layer,
            map,
        );
    }
    if full.printer.gcode.enable_long_retraction_when_cut.0 == ENABLE_FILAMENT_LONG_RETRACTION {
        overlay!(
            runtime.printer.gcode.retraction_distances_when_cut,
            &overrides.filament_retraction_distances_when_cut,
            map,
            raw,
            "filament_retraction_distances_when_cut"
        );
    }
    // The fixed source fills the bool temporary instead, leaving its float override empty here.
    overlay!(
        runtime.project.gcode.retraction_length,
        &overrides.filament_retraction_length,
        map,
        raw,
        "filament_retraction_length"
    );
    overlay!(
        runtime.project.print.retraction_minimum_travel,
        &overrides.filament_retraction_minimum_travel,
        map,
        raw,
        "filament_retraction_minimum_travel"
    );
    overlay!(
        runtime.project.gcode.retraction_speed,
        &overrides.filament_retraction_speed,
        map,
        raw,
        "filament_retraction_speed"
    );
    overlay!(
        runtime.project.print.wipe,
        &overrides.filament_wipe,
        map,
        raw,
        "filament_wipe"
    );
    overlay!(
        runtime.project.print.wipe_distance,
        &overrides.filament_wipe_distance,
        map,
        raw,
        "filament_wipe_distance"
    );
    overlay!(
        runtime.project.gcode.z_hop,
        &overrides.filament_z_hop,
        map,
        raw,
        "filament_z_hop"
    );
    overlay!(
        runtime.printer.gcode.z_hop_types,
        &overrides.filament_z_hop_types,
        map,
        raw,
        "filament_z_hop_types"
    );
    Ok(())
}

pub(crate) fn effective_retraction(settings: &ProjectSettings) -> [super::super::OrcaFloats; 4] {
    let map = FallbackMap::FilamentMap(&settings.project.gcode.filament_map.0);
    let overrides = &settings.filament.retract_overrides;
    let mut values = [
        settings.project.gcode.retraction_length.clone(),
        settings.project.gcode.retract_restart_extra.clone(),
        settings.project.gcode.retraction_speed.clone(),
        settings.project.gcode.deretraction_speed.clone(),
    ];
    apply_nullable(&mut values[0].0, &overrides.filament_retraction_length, map);
    apply_nullable(
        &mut values[1].0,
        &overrides.filament_retract_restart_extra,
        map,
    );
    apply_nullable(&mut values[2].0, &overrides.filament_retraction_speed, map);
    apply_nullable(
        &mut values[3].0,
        &overrides.filament_deretraction_speed,
        map,
    );
    values
}

fn apply_nullable<T: Clone>(machine: &mut Vec<T>, filament: &[Nullable<T>], map: FallbackMap<'_>) {
    if machine.is_empty() || filament.is_empty() {
        return;
    }
    let defaults = machine.clone();
    let len = match map {
        FallbackMap::FilamentMap(filament_map) => filament_map.len(),
        FallbackMap::MachineSlots(_) => filament.len(),
    };
    machine.resize(len, defaults[0].clone());
    for (index, target) in machine.iter_mut().enumerate() {
        let override_value = filament
            .get(index)
            .or_else(|| filament.first())
            .expect("validated nullable override vector is nonempty");
        *target = match override_value {
            Nullable::Value(value) => value.clone(),
            Nullable::Nil => {
                let default_index = match map {
                    FallbackMap::FilamentMap(filament_map) => filament_map[index]
                        .0
                        .checked_sub(1)
                        .and_then(|slot| usize::try_from(slot).ok())
                        .filter(|&slot| slot < defaults.len())
                        .unwrap_or(0),
                    // Config.hpp:806-809: 0-based machine slots with get_at-style clamp.
                    FallbackMap::MachineSlots(slots) => slots
                        .get(index)
                        .copied()
                        .filter(|&slot| slot < defaults.len())
                        .unwrap_or_else(|| index.min(defaults.len() - 1)),
                };
                defaults[default_index].clone()
            }
        };
    }
}
