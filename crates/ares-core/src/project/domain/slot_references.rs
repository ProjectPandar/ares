use super::Project;
use crate::{
    OrcaInt,
    gcode_processor::{CustomGCodeItem, CustomGCodeType},
    options::NozzleVolumeType,
    plater::SlotChange,
    project::{
        model_settings::Metadata,
        plate_config::{parse_int_list, parse_plate_filament_map, parse_plate_volume_map},
    },
};

impl Project {
    pub(crate) fn remap_slot_references(&mut self, change: SlotChange) {
        let remap_paint =
            |slot| u8::try_from(change.assignment(i32::from(slot), 0)).unwrap_or_default();
        for object in &mut self.objects {
            remap_assignment(&mut object.region_overrides.extruder, change);
            for selector in [
                &mut object.object_overrides.support_filament,
                &mut object.object_overrides.support_interface_filament,
            ] {
                *selector = selector.and_then(|slot| change.surviving(slot.0).map(OrcaInt));
            }
            for volume in &mut object.volumes {
                remap_assignment(&mut volume.region_overrides.extruder, change);
                volume
                    .mesh
                    .mmu_segmentation_facets
                    .remap_states(remap_paint);
            }
        }
        for info in self.plates_custom_gcodes.values_mut() {
            info.gcodes
                .retain_mut(|item| remap_tool_change(item, change));
        }
        // `PartPlate.cpp:5914-5927`: the first extruder's flow, Hybrid as Standard.
        let volume = match self.settings.project.gcode.nozzle_volume_type.0.first() {
            None | Some(NozzleVolumeType::Hybrid) => NozzleVolumeType::Standard,
            Some(&volume) => volume,
        };
        for plate in &mut self.documents.model_settings.plates {
            remap_plate_metadata(&mut plate.metadata, change, volume as i32);
        }
    }
}

fn remap_tool_change(item: &mut CustomGCodeItem, change: SlotChange) -> bool {
    if item.kind != CustomGCodeType::ToolChange {
        return true;
    }
    let replacement = match change {
        SlotChange::Remove { replacement, .. } => replacement,
        SlotChange::Insert { .. } => None,
    };
    let Some(slot) = change.surviving(item.extruder).or(replacement) else {
        return false;
    };
    item.extruder = slot;
    true
}

fn remap_plate_metadata(metadata: &mut [Metadata], change: SlotChange, volume: i32) {
    let ranges = metadata
        .iter()
        .rfind(|item| item.key == "other_layers_print_sequence_nums")
        .and_then(|item| item.value.parse().ok())
        .unwrap_or_default();
    for item in metadata {
        let updated = match item.key.as_str() {
            "first_layer_print_sequence" => parse_int_list(&item.value).map(|mut order| {
                change.remap_order(&mut order, true);
                order
            }),
            "other_layers_print_sequence" => {
                parse_int_list(&item.value).and_then(|values| remap_ranges(&values, ranges, change))
            }
            "filament_maps" | "filament_map" => {
                parse_plate_filament_map(&item.value).map(|mut map| {
                    change.remap_map(&mut map, 1, 1);
                    map
                })
            }
            "filament_volume_maps" => parse_plate_volume_map(&item.value).map(|mut map| {
                change.remap_map(&mut map, volume, NozzleVolumeType::Standard as i32);
                map
            }),
            _ => continue,
        };
        if let Some(values) = updated {
            item.value = values
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(" ");
        }
    }
}

/// The flat ranges, `begin end order..` each, split as `get_other_layers_print_sequence` does
/// (`ParameterUtils.cpp:17-48` (v2.5.5)): equal widths, without the remainder.
fn remap_ranges(values: &[i32], ranges: usize, change: SlotChange) -> Option<Vec<i32>> {
    if ranges == 0 || values.is_empty() || !values.len().is_multiple_of(ranges) {
        return None;
    }
    let width = values.len() / ranges;
    if width < 3 {
        return None;
    }
    let mut remapped = Vec::with_capacity(values.len() + ranges);
    for range in values.chunks_exact(width).take(ranges) {
        let mut order = range[2..].to_vec();
        change.remap_order(&mut order, false);
        remapped.extend_from_slice(&range[..2]);
        remapped.extend(order);
    }
    Some(remapped)
}

fn remap_assignment(slot: &mut Option<OrcaInt>, change: SlotChange) {
    *slot = slot.map(|slot| OrcaInt(change.assignment(slot.0, 1)));
}
