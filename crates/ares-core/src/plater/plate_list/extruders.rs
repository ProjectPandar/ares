//! A plate's filaments and the instances it holds whole (`PartPlate.cpp` at v2.5.0-beta
//! `345efec64`): `get_extruders(conside_custom_gcode, config, config)` (`:3075-3245`),
//! `get_extruders_under_cli(conside_custom_gcode, full_config)` (`:3247-3417`),
//! `ModelVolume::get_extruders` (`Model.cpp:2690-2740`), and `contain_instance_totally` /
//! `contain_any_instance_totally` (`PartPlate.cpp:4494-4521`) over `check_outside` (`outside.rs`).

use super::{InstanceKey, OutsideInputs, PlateList};
use crate::gcode_processor::CustomGCodeType;
use crate::options::{OrcaInt, RegionOptionOverrides};
use crate::project_slice::gcode_emit::wipe_tower_estimate::{
    config::DynamicPrintConfig, expand_mixed_filaments, has_any_mixed_filament,
};
use crate::{Project, ProjectObject, ProjectVolume, ProjectVolumeType, SliceError};

/// `ModelVolume::get_extruders`: the painted filaments, then the volume's own one.
pub(crate) fn volume_extruders(object: &ProjectObject, volume: &ProjectVolume) -> Vec<i32> {
    if matches!(
        volume.volume_type(),
        ProjectVolumeType::NegativeVolume
            | ProjectVolumeType::SupportBlocker
            | ProjectVolumeType::SupportEnforcer
    ) {
        return Vec::new();
    }
    let used = volume.mesh().mmu_segmentation_facets.used_states();
    let mut extruders: Vec<i32> = (1..used.len())
        .filter(|&state| used[state])
        .map(|state| state as i32)
        .collect();
    // `extruder_id`: the volume's extruder, else the object's, else 1.
    let extruder = volume.effective_filament(object);
    if extruder > 0 {
        extruders.push(extruder);
    }
    extruders
}

impl PlateList {
    /// `contain_instance_totally`.
    pub(in crate::plater) fn contains_totally(
        &self,
        index: usize,
        key: InstanceKey,
        inputs: OutsideInputs<'_>,
    ) -> Result<bool, SliceError> {
        Ok(self.plates[index].instances.contains(&key) && !self.outside(index, key, inputs)?)
    }

    pub(in crate::plater) fn contains_any_totally(
        &self,
        index: usize,
        object: usize,
        inputs: OutsideInputs<'_>,
    ) -> Result<bool, SliceError> {
        for instance in 0..inputs.0.objects()[object].instances().len() {
            if self.contains_totally(index, (object, instance), inputs)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `get_extruders(custom_gcode, config, config)` (`PartPlate.cpp:3076-3245`): the 1-based
    /// filaments of objects wholly inside the plate, their supports and, with `custom_gcode`
    /// (`conside_custom_gcode`), its tool changes, mixed slots expanded.
    pub(in crate::plater) fn plate_extruders(
        &self,
        index: usize,
        inputs: OutsideInputs<'_>,
        custom_gcode: bool,
    ) -> Result<Vec<i32>, SliceError> {
        self.plate_extruders_with(index, inputs, custom_gcode, true)
    }

    /// `get_extruders(custom_gcode, expand_mixed_slots)` (`PartPlate.cpp:3076-3245`).
    pub(in crate::plater) fn plate_extruders_with(
        &self,
        index: usize,
        inputs: OutsideInputs<'_>,
        custom_gcode: bool,
        expand_mixed: bool,
    ) -> Result<Vec<i32>, SliceError> {
        let (project, config, _) = inputs;
        if project.objects().is_empty() {
            return Ok(Vec::new());
        }
        let mut objects = Vec::new();
        for object_index in 0..project.objects().len() {
            if self.contains_any_totally(index, object_index, inputs)? {
                objects.push(object_index);
            }
        }
        Ok(self.collect_extruders(
            index,
            (project, config),
            &objects,
            CollectOptions {
                custom_gcode,
                reset_print_wide_ids: true,
                expand_mixed,
            },
        ))
    }

    /// `get_extruders_under_cli(custom_gcode, full_config)` (`PartPlate.cpp:3247-3417`): walks
    /// `obj_to_instance_set`, skips unprintable instances, and counts printable instances even
    /// when partially or wholly outside the plate.
    pub(in crate::plater) fn plate_extruders_under_cli(
        &self,
        index: usize,
        (project, config): (&Project, &DynamicPrintConfig),
        custom_gcode: bool,
    ) -> Vec<i32> {
        let objects: Vec<usize> = self.plates[index]
            .instances
            .iter()
            .filter_map(|&(object_index, instance_index)| {
                let instance = project
                    .objects()
                    .get(object_index)?
                    .instances()
                    .get(instance_index)?;
                instance.printable().then_some(object_index)
            })
            .collect();
        self.collect_extruders(
            index,
            (project, config),
            &objects,
            CollectOptions {
                custom_gcode,
                reset_print_wide_ids: false,
                expand_mixed: true,
            },
        )
    }

    fn collect_extruders(
        &self,
        index: usize,
        (project, config): (&Project, &DynamicPrintConfig),
        objects: &[usize],
        options: CollectOptions,
    ) -> Vec<i32> {
        let CollectOptions {
            custom_gcode,
            reset_print_wide_ids,
            expand_mixed,
        } = options;
        let mut extruders = Vec::new();
        let filament_count = filament_slot_count(config);
        let stale_feature = if reset_print_wide_ids { 0 } else { 1 };
        let stale_support = if reset_print_wide_ids {
            filament_count
        } else {
            1
        };
        let global =
            |key: &str, past_last: i32| print_wide_filament(config, key, filament_count, past_last);
        let glb_support_intf = global("support_interface_filament", stale_support);
        let glb_support = global("support_filament", stale_support);
        let (mut glb_outer_wall, mut glb_inner_wall) = (
            global("outer_wall_filament_id", stale_feature),
            global("inner_wall_filament_id", stale_feature),
        );
        if glb_outer_wall == 0 {
            glb_outer_wall = glb_inner_wall;
        }
        if glb_inner_wall == 0 {
            glb_inner_wall = glb_outer_wall;
        }
        let glb_sparse_infill = global("sparse_infill_filament_id", stale_feature);
        let glb_internal_solid = global("internal_solid_filament_id", stale_feature);
        let glb_top_surface = global("top_surface_filament_id", stale_feature);
        let glb_bottom_surface = global("bottom_surface_filament_id", stale_feature);
        let glb_support_enabled =
            config.option("enable_support").bool() || config.option("raft_layers").int() > 0;
        for &object_index in objects {
            let object = &project.objects()[object_index];
            append_volume_and_layer_range_filaments(object, filament_count, &mut extruders);
            let options = object.object_overrides();
            let object_support =
                if options.enable_support.is_some() || options.raft_layers.is_some() {
                    options.enable_support.is_some_and(|enable| enable.0)
                        || options.raft_layers.is_some_and(|layers| layers.0 > 0)
                } else {
                    glb_support_enabled
                };
            if object_support {
                let intf = options.support_interface_filament.map_or(0, |id| id.0);
                append_fallback(&mut extruders, intf, filament_count, glb_support_intf);
                let support = options.support_filament.map_or(0, |id| id.0);
                append_fallback(&mut extruders, support, filament_count, glb_support);
            }
            let region = object.region_overrides();
            let own = |value: Option<OrcaInt>| value.map_or(0, |id| id.0);
            let outer = match own(region.outer_wall_filament_id) {
                0 => own(region.inner_wall_filament_id),
                id => id,
            };
            append_fallback(&mut extruders, outer, filament_count, glb_outer_wall);
            let inner = match own(region.inner_wall_filament_id) {
                0 => own(region.outer_wall_filament_id),
                id => id,
            };
            append_fallback(&mut extruders, inner, filament_count, glb_inner_wall);
            append_fallback(
                &mut extruders,
                own(region.sparse_infill_filament_id),
                filament_count,
                glb_sparse_infill,
            );
            append_fallback(
                &mut extruders,
                own(region.internal_solid_filament_id),
                filament_count,
                glb_internal_solid,
            );
            append_fallback(
                &mut extruders,
                own(region.top_surface_filament_id),
                filament_count,
                glb_top_surface,
            );
            append_fallback(
                &mut extruders,
                own(region.bottom_surface_filament_id),
                filament_count,
                glb_bottom_surface,
            );
        }
        if custom_gcode {
            let filaments = config.option("filament_colour").strings().len();
            let gcodes = self.plates[index]
                .source
                .and_then(|source| project.plates_custom_gcodes().get(&(source as i32)));
            extruders.extend(
                gcodes
                    .into_iter()
                    .flat_map(|info| &info.gcodes)
                    .filter(|item| {
                        item.kind == CustomGCodeType::ToolChange
                            && item.extruder as usize <= filaments
                    })
                    .map(|item| item.extruder),
            );
        }
        extruders.sort_unstable();
        extruders.dedup();
        let is_mixed = config.option("filament_is_mixed");
        if expand_mixed && has_any_mixed_filament(is_mixed.bools()) {
            let slots: Vec<u32> = extruders
                .iter()
                .filter(|&&id| id >= 1)
                .map(|&id| (id - 1) as u32)
                .collect();
            let components = config.option("filament_mixed_components");
            extruders = expand_mixed_filaments(&slots, is_mixed.bools(), components.strings())
                .into_iter()
                .map(|id| id as i32 + 1)
                .collect();
        }
        extruders
    }
}

struct CollectOptions {
    custom_gcode: bool,
    reset_print_wide_ids: bool,
    expand_mixed: bool,
}

fn append_fallback(out: &mut Vec<i32>, own: i32, filament_count: i32, global: i32) {
    if own != 0 {
        out.push(printed_filament(own, filament_count));
    } else if global != 0 {
        out.push(global);
    }
}

fn remap_stale_extruder(extruders: &mut [i32], own: i32, filament_count: i32) {
    if own <= filament_count {
        return;
    }
    for id in extruders {
        if *id == own {
            *id = 1;
        }
    }
}

fn filament_slot_count(config: &DynamicPrintConfig) -> i32 {
    config.option("filament_colour").strings().len() as i32
}

fn printed_filament(filament_id: i32, filament_count: i32) -> i32 {
    if filament_id <= filament_count {
        filament_id
    } else {
        1
    }
}

fn print_wide_filament(
    config: &DynamicPrintConfig,
    key: &str,
    filament_count: i32,
    past_last_slot: i32,
) -> i32 {
    let filament_id = config.option(key).int() as i32;
    if filament_id <= filament_count {
        filament_id
    } else {
        past_last_slot
    }
}

type FeatureFilament = fn(&RegionOptionOverrides) -> Option<OrcaInt>;

const FEATURE_FILAMENTS: [FeatureFilament; 6] = [
    |config| config.outer_wall_filament_id,
    |config| config.inner_wall_filament_id,
    |config| config.sparse_infill_filament_id,
    |config| config.internal_solid_filament_id,
    |config| config.top_surface_filament_id,
    |config| config.bottom_surface_filament_id,
];

fn append_filament_setting(id: Option<OrcaInt>, filament_count: i32, out: &mut Vec<i32>) {
    if let Some(id) = id.filter(|id| id.0 > 0) {
        out.push(printed_filament(id.0, filament_count));
    }
}

fn append_feature_filaments(
    config: &RegionOptionOverrides,
    filament_count: i32,
    out: &mut Vec<i32>,
) {
    for feature in FEATURE_FILAMENTS {
        append_filament_setting(feature(config), filament_count, out);
    }
}

fn append_volume_and_layer_range_filaments(
    object: &ProjectObject,
    filament_count: i32,
    out: &mut Vec<i32>,
) {
    for volume in object.volumes() {
        let mut volume_extruders = volume_extruders(object, volume);
        remap_stale_extruder(
            &mut volume_extruders,
            volume.effective_filament(object),
            filament_count,
        );
        out.extend(volume_extruders);
        if matches!(
            volume.volume_type(),
            ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier
        ) {
            append_feature_filaments(volume.region_overrides(), filament_count, out);
        }
    }
    for range in object.layer_config_ranges() {
        append_filament_setting(range.region_overrides().extruder, filament_count, out);
        append_feature_filaments(range.region_overrides(), filament_count, out);
    }
}
