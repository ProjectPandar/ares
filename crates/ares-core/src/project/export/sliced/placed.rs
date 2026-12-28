use std::collections::BTreeMap;

use super::super::{
    SavedModel,
    package::{EffectivePlate, SavedPlate},
    saved_presets::assign_geometric,
};
use super::object_ids::reloaded_plate_object_offset;
use crate::{
    ConfigOverrides, gcode_processor::PlateInstance, project::CliPlatePlacement,
    project_slice::gcode_emit::instance_name,
};

/// The plates of the loaded, moved and arranged project (`OrcaSlicer.cpp:7345,8081`).
pub(super) struct PlacedPlates {
    pub(super) settings: Vec<EffectivePlate>,
    pub(super) custom_gcodes: (super::custom_gcodes::CustomGCodePlates, String, String),
    members: BTreeMap<u32, Vec<PlateInstance>>,
    object_ids: BTreeMap<u32, usize>,
    pub(super) arranged: bool,
    pub(super) reload_offset: u32,
}

impl PlacedPlates {
    /// `bbs_3mf.cpp:8825-8869` numbers the objects of a plate and the copies of each object.
    pub(super) fn members(
        &self,
        plate: u32,
        gcode_names: bool,
        model_order: &[u32],
        sliced: &[PlateInstance],
    ) -> Vec<PlateInstance> {
        let mut members = self.members[&plate].clone();
        for instance in sliced.iter().filter(|instance| instance.skipped) {
            let Some(model_index) = model_order
                .get(instance.model_index)
                .and_then(|id| self.object_ids.get(id))
                .copied()
            else {
                continue;
            };
            if let Some(member) = members.iter_mut().find(|member| {
                member.model_index == model_index
                    && member.instance_index == instance.instance_index
            }) {
                member.skipped = true;
            }
        }
        if !gcode_names {
            return members;
        }
        for (object, copies) in members
            .chunk_by_mut(|a, b| a.model_index == b.model_index)
            .enumerate()
        {
            for (copy, member) in copies.iter_mut().enumerate() {
                member.name = instance_name(&member.name, object as u32, copy as u32);
            }
        }
        members
    }
}

/// The exported model takes the poses of the placed project. Its plate records hold the instances
/// that lie on each plate (`PartPlate.cpp:7490-7544,8450-8454`), for sliced and unsliced plates
/// alike. Objects that the selected import left out have no record.
pub(super) fn place_model(
    project: &crate::Project,
    object_ids: BTreeMap<u32, usize>,
    model: &mut SavedModel,
    overrides: &ConfigOverrides,
) -> PlacedPlates {
    let objects = project.objects();
    for object in objects {
        let Some(&index) = object_ids.get(&object.id()) else {
            continue;
        };
        for instance in object.instances() {
            model.objects[index].instances[instance.instance_id() as usize].transform =
                instance.transform();
        }
    }
    let mut assigned: Vec<_> = project
        .plates()
        .iter()
        .map(|_| SavedPlate::plain(Vec::new()))
        .collect();
    assign_geometric(project, &mut assigned);
    let mut settings = EffectivePlate::for_project(project, overrides);
    let mut members = BTreeMap::new();
    for (record, plate) in settings.iter_mut().zip(assigned) {
        let mut instances: Vec<_> = plate
            .instances
            .into_iter()
            .filter_map(|(object, instance_index, identify_id)| {
                let object = &objects[object];
                let &model_index = object_ids.get(&object.id())?;
                Some(PlateInstance {
                    model_index,
                    instance_index,
                    transform: model.objects[model_index].instances[instance_index as usize]
                        .transform,
                    identify_id,
                    name: object.name().to_owned(),
                    skipped: object.instances()[instance_index as usize].skipped(),
                })
            })
            .collect();
        instances.sort_unstable_by_key(|member| (member.model_index, member.instance_index));
        record.instances = instances
            .iter()
            .map(|member| {
                (
                    member.model_index,
                    member.instance_index,
                    member.identify_id,
                )
            })
            .collect();
        members.insert(record.plate_id, instances);
    }
    PlacedPlates {
        settings,
        custom_gcodes: super::custom_gcodes::archive_inputs(project),
        members,
        object_ids,
        arranged: project.cli_plate_placement == CliPlatePlacement::Arranged,
        reload_offset: project.cli_arrange_retry_ids
            + reloaded_plate_object_offset(
                project.cli_arranged_plate_reloads * project.plates().len() as u32,
            ),
    }
}
