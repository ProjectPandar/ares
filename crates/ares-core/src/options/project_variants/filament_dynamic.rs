//! Per-variant filament column expansion for dynamic nozzle groupings
//! (`Print.cpp:4760-4908`, `PrintConfig.cpp:11967-12085`).

use std::cmp::Ordering;

use crate::{
    ExtruderType, NozzleVolumeType, SliceError,
    options::{ProjectSettings, project_config_views::ProjectConfigViews},
    project::raw_settings::ProjectSettingsRaw,
};

use super::{
    filament,
    index::{get_at, get_index_for_extruder},
    nozzle_inventory::{NozzleInventory, volume_variant},
    remap_filament_self_index,
};

/// `PrintConfig.hpp:896-908`: ordered by `(extruder_type, volume)` only so a
/// `BTreeSet` retains the first `extruder_id` seen for that variant pair.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FilamentVariantUse {
    pub(crate) extruder_type: ExtruderType,
    pub(crate) volume: i32,
    pub(crate) extruder_id: usize,
}

impl FilamentVariantUse {
    fn key(self) -> (u8, i32) {
        (self.extruder_type as u8, self.volume)
    }
}

impl PartialEq for FilamentVariantUse {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for FilamentVariantUse {}

impl PartialOrd for FilamentVariantUse {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FilamentVariantUse {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}

/// `Print.cpp:4834-4888` + `PrintConfig.cpp:11967-12085`: expand
/// `filament_options_with_variant` and `filament_self_index` on `full` to one
/// column per `(filament, variant)` pair used across layers, then apply the
/// retract overrides on `runtime` keyed by each slot's machine variant column.
pub(crate) fn refresh_dynamic_filament_variants(
    checkpoint: &ProjectSettings,
    current: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    uses: &[Vec<FilamentVariantUse>],
) -> Result<ProjectConfigViews, SliceError> {
    let filament_map = &current.project.gcode.filament_map.0;
    let filament_count = filament_map.len();
    let extruder_types = &checkpoint.printer.gcode.extruder_type.0;
    let nozzle_volumes = &checkpoint.project.gcode.nozzle_volume_type.0;
    let variants = &checkpoint.filament.gcode.filament_extruder_variant.0;
    if filament_count == 0 || extruder_types.is_empty() || nozzle_volumes.is_empty() {
        return crate::options::project_config_views::resolve_project_config_views(
            current.clone(),
            raw,
        );
    }

    let inventory = NozzleInventory::read(raw);
    let extruder_count = checkpoint.project.print.nozzle_diameter.0.len();
    let extra_volumes = inventory.has_extra_volumes(extruder_count);
    let sized_volumes = checkpoint.project.gcode.filament_volume_map.0.len() == filament_count;
    let ids = &checkpoint.project.preset.filament_self_index.0;
    let groups = &checkpoint.printer.remaining.extruder_variant_list.0;
    let print_ids = &checkpoint.process.region.print_extruder_id.0;
    let print_variants = &checkpoint.process.region.print_extruder_variant.0;

    let mut slot_param_indices = Vec::with_capacity(filament_count * 2);
    let mut slot_machine_indices = Vec::with_capacity(filament_count * 2);
    let mut resolve_slot =
        |f_index: usize, extruder_type: ExtruderType, volume: i32, extruder_id_1based: i32| {
            let variant = volume_variant(extruder_type, volume);
            let filament_id = f_index as i32 + 1;
            let param_index =
                get_index_for_extruder((filament_id, &variant), Some(ids), variants, groups, 1)
                    .unwrap_or_else(|| ids.iter().position(|id| id.0 == filament_id).unwrap_or(0));
            slot_param_indices.push(param_index);
            let machine_index = get_index_for_extruder(
                (extruder_id_1based, &variant),
                Some(print_ids),
                print_variants,
                groups,
                1,
            )
            .unwrap_or(0);
            slot_machine_indices.push(machine_index);
        };

    for (f_index, mapped) in filament_map.iter().enumerate() {
        if let Some(filament_uses) = uses.get(f_index)
            && !filament_uses.is_empty()
        {
            for &variant_use in filament_uses {
                resolve_slot(
                    f_index,
                    variant_use.extruder_type,
                    variant_use.volume,
                    variant_use.extruder_id as i32 + 1,
                );
            }
        } else {
            let physical = mapped
                .0
                .checked_sub(1)
                .and_then(|value| usize::try_from(value).ok())
                .unwrap_or(0);
            let extruder_type = *get_at(extruder_types, physical, "extruder_type")?;
            let nominal = *get_at(nozzle_volumes, physical, "nozzle_volume_type")?;
            let volume = if sized_volumes && (extra_volumes || nominal == NozzleVolumeType::Hybrid)
            {
                checkpoint.project.gcode.filament_volume_map.0[f_index].0
            } else {
                nominal as i32
            };
            resolve_slot(f_index, extruder_type, volume, mapped.0);
        }
    }

    let mut refreshed = current.clone();
    filament::materialize(&mut refreshed, checkpoint, &slot_param_indices);
    remap_filament_self_index(&mut refreshed, checkpoint, &slot_param_indices);
    crate::options::project_config_views::resolve_project_config_views_with_slots(
        refreshed,
        raw,
        &slot_machine_indices,
    )
}
