//! A plate's filaments and the instances it holds whole (`PartPlate.cpp` at v2.5.0-beta
//! `345efec64`): `get_extruders(conside_custom_gcode, config, config)` (`:3075-3245`),
//! `get_extruders_under_cli(conside_custom_gcode, full_config)` (`:3247-3417`),
//! `ModelVolume::get_extruders` (`Model.cpp:2690-2740`), and `contain_instance_totally` /
//! `contain_any_instance_totally` (`PartPlate.cpp:4494-4521`) over `check_outside` (`outside.rs`).

use super::{InstanceKey, OutsideInputs, PlateList};
use crate::gcode_processor::CustomGCodeType;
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
    let extruder = volume
        .region_overrides()
        .extruder
        .filter(|extruder| extruder.0 != 0)
        .or(object.region_overrides().extruder)
        .map_or(1, |extruder| extruder.0);
    if extruder > 0 {
        extruders.push(extruder);
    }
    extruders
}

/// An object override, else the global value, where 0 means unset.
fn role_filament(object: Option<i32>, global: i32) -> Option<i32> {
    match object.unwrap_or(0) {
        0 if global != 0 => Some(global),
        0 => None,
        id => Some(id),
    }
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

    pub(in crate::plater) fn contains_totally_cli(
        &self,
        index: usize,
        key: InstanceKey,
        project: &Project,
        config: &DynamicPrintConfig,
    ) -> Result<bool, SliceError> {
        Ok(self.plates[index].instances.contains(&key)
            && !self.outside_cli(index, key, project, config)?)
    }

    pub(in crate::plater) fn contains_any_totally_cli(
        &self,
        index: usize,
        object: usize,
        project: &Project,
        config: &DynamicPrintConfig,
    ) -> Result<bool, SliceError> {
        for instance in 0..project.objects()[object].instances().len() {
            if self.contains_totally_cli(index, (object, instance), project, config)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `contain_any_instance_totally`.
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

    pub(in crate::plater) fn plate_extruders_cli(
        &self,
        index: usize,
        (project, config): (&Project, &DynamicPrintConfig),
        custom_gcode: bool,
    ) -> Result<Vec<i32>, SliceError> {
        if project.objects().is_empty() {
            return Ok(Vec::new());
        }
        let mut objects = Vec::new();
        for object_index in 0..project.objects().len() {
            if self.contains_any_totally_cli(index, object_index, project, config)? {
                objects.push(object_index);
            }
        }
        Ok(self.collect_extruders(index, (project, config), &objects, custom_gcode))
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
        Ok(self.collect_extruders(index, (project, config), &objects, custom_gcode))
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
        self.collect_extruders(index, (project, config), &objects, custom_gcode)
    }

    fn collect_extruders(
        &self,
        index: usize,
        (project, config): (&Project, &DynamicPrintConfig),
        objects: &[usize],
        custom_gcode: bool,
    ) -> Vec<i32> {
        let mut extruders = Vec::new();
        let global = |key: &str| config.option(key).int() as i32;
        let (mut outer_wall, mut inner_wall) = (
            global("outer_wall_filament_id"),
            global("inner_wall_filament_id"),
        );
        if outer_wall == 0 {
            outer_wall = inner_wall;
        }
        if inner_wall == 0 {
            inner_wall = outer_wall;
        }
        let internal_solid = global("internal_solid_filament_id");
        let top_surface = match global("top_surface_filament_id") {
            0 => internal_solid,
            id => id,
        };
        let bottom_surface = match global("bottom_surface_filament_id") {
            0 => internal_solid,
            id => id,
        };
        let support = config.option("enable_support").bool() || global("raft_layers") > 0;
        for &object_index in objects {
            let object = &project.objects()[object_index];
            for volume in object.volumes() {
                extruders.extend(volume_extruders(object, volume));
            }
            extruders.extend(object.layer_config_ranges().iter().filter_map(|range| {
                range
                    .region_overrides()
                    .extruder
                    .filter(|id| id.0 > 0)
                    .map(|id| id.0)
            }));
            let options = object.object_overrides();
            let object_support =
                if options.enable_support.is_some() || options.raft_layers.is_some() {
                    options.enable_support.is_some_and(|enable| enable.0)
                        || options.raft_layers.is_some_and(|layers| layers.0 > 0)
                } else {
                    support
                };
            if object_support {
                extruders.extend(role_filament(
                    options.support_interface_filament.map(|id| id.0),
                    global("support_interface_filament"),
                ));
                extruders.extend(role_filament(
                    options.support_filament.map(|id| id.0),
                    global("support_filament"),
                ));
            }
            let region = object.region_overrides();
            let own = |value: Option<crate::options::OrcaInt>| value.map(|id| id.0);
            let outer = own(region.outer_wall_filament_id)
                .filter(|&id| id != 0)
                .or(own(region.inner_wall_filament_id));
            let inner = own(region.inner_wall_filament_id)
                .filter(|&id| id != 0)
                .or(own(region.outer_wall_filament_id));
            let solid = own(region.internal_solid_filament_id).unwrap_or(0);
            let top = own(region.top_surface_filament_id)
                .filter(|&id| id != 0)
                .unwrap_or(solid);
            let bottom = own(region.bottom_surface_filament_id)
                .filter(|&id| id != 0)
                .unwrap_or(solid);
            extruders.extend(role_filament(outer, outer_wall));
            extruders.extend(role_filament(inner, inner_wall));
            extruders.extend(role_filament(
                own(region.sparse_infill_filament_id),
                global("sparse_infill_filament_id"),
            ));
            extruders.extend(role_filament(Some(solid), internal_solid));
            extruders.extend(role_filament(Some(top), top_surface));
            extruders.extend(role_filament(Some(bottom), bottom_surface));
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
        if has_any_mixed_filament(is_mixed.bools()) {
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
