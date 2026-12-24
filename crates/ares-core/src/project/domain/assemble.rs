//! `ObjectList::merge(true)` (`GUI_ObjectList.cpp:3132-3363`): merge selected objects or
//! instances into one fresh `Assembly` object with one instance and baked world transforms.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Point3d, SliceError, Transform3d};

use super::{Project, ProjectInstance, ProjectObject, ProjectVolume};

mod merge;
use merge::{
    append_split_members, assembly_bounds, assembly_center, assign_volume_ids, local_brim_points,
    merge_members, remove_partial_instances, select_object_row, shift_volumes, volume_extruder,
    volume_sort_key, whole_object_plan,
};

pub(super) struct Member {
    pub(super) instance_transform: Transform3d,
    pub(super) printable: bool,
    pub(super) auto_drop: bool,
    pub(super) volumes: Vec<ProjectVolume>,
    pub(super) metadata: Vec<(String, String)>,
    pub(super) layer_ranges: Vec<crate::project::layer_config_ranges::LayerConfigRange>,
    pub(super) brim_points: Vec<crate::project::brim_ear_points::BrimPoint>,
    pub(super) source_model_path: String,
}

struct MemberPlan {
    members: Vec<Member>,
    removed_whole: Vec<usize>,
    partial_removals: BTreeMap<usize, BTreeSet<usize>>,
}

pub(super) struct OrderPlan {
    pub(super) members: Vec<(usize, usize)>,
    pub(super) removed_whole: Vec<usize>,
    pub(super) partial_removals: BTreeMap<usize, BTreeSet<usize>>,
}

impl Project {
    pub(crate) fn assemble_selection(
        &mut self,
        objects: &[usize],
        instances: &[(usize, usize)],
        identify_id: u32,
    ) -> Result<(), SliceError> {
        self.validate_assemble_selection(objects, instances)?;
        let plan = self.plan_assemble_members(objects, instances)?;
        let assembly = self.build_assembly(&plan.members, identify_id)?;
        self.install_assembly(plan, assembly);
        Ok(())
    }

    fn validate_assemble_selection(
        &self,
        objects: &[usize],
        instances: &[(usize, usize)],
    ) -> Result<(), SliceError> {
        if objects.is_empty() && instances.is_empty() {
            return Err(SliceError::InvalidInput(
                "no objects or instances selected".to_owned(),
            ));
        }
        let mut selected = BTreeSet::new();
        for &object in objects {
            self.validate_assemble_object(object)?;
            selected.insert(object);
        }
        for &(object, instance) in instances {
            self.validate_assemble_object(object)?;
            if instance >= self.objects[object].instances.len() {
                return Err(SliceError::InvalidInput(format!(
                    "no instance {instance} of object {object}"
                )));
            }
            selected.insert(object);
        }
        if selected.iter().any(|&object| self.objects[object].is_cut()) {
            return Err(SliceError::InvalidInput(
                "cut objects cannot be assembled".to_owned(),
            ));
        }
        Ok(())
    }

    fn validate_assemble_object(&self, object: usize) -> Result<(), SliceError> {
        let item = self
            .objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        if item.instances.is_empty() {
            return Err(SliceError::InvalidInput(format!(
                "object {object} has no instances"
            )));
        }
        Ok(())
    }

    fn plan_assemble_members(
        &self,
        objects: &[usize],
        instances: &[(usize, usize)],
    ) -> Result<MemberPlan, SliceError> {
        let ordered = self.assemble_order(objects, instances);
        let members = ordered
            .members
            .into_iter()
            .map(|(object, instance)| self.assemble_member(object, instance))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(MemberPlan {
            members,
            removed_whole: ordered.removed_whole,
            partial_removals: ordered.partial_removals,
        })
    }

    fn assemble_order(&self, objects: &[usize], instances: &[(usize, usize)]) -> OrderPlan {
        let mut plan = OrderPlan {
            members: Vec::new(),
            removed_whole: Vec::new(),
            partial_removals: BTreeMap::new(),
        };
        if instances.is_empty() {
            whole_object_plan(objects, &mut plan);
            return plan;
        }
        let mut grouped: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for &object in objects {
            select_object_row(&mut grouped, object, self.objects[object].instances.len());
        }
        for &(object, instance) in instances {
            grouped.entry(object).or_default().insert(instance);
        }
        let mut existing = Vec::new();
        let mut added = Vec::new();
        for (&object, selected) in &grouped {
            let count = self.objects[object].instances.len();
            if selected.is_empty() || selected.len() == count {
                existing.push((object, 0));
                plan.removed_whole.push(object);
            } else {
                plan.partial_removals.insert(object, selected.clone());
            }
            append_split_members(object, selected, count, &mut added);
        }
        plan.members = existing;
        plan.members.extend(added);
        plan
    }

    fn assemble_member(&self, object: usize, instance: usize) -> Result<Member, SliceError> {
        let source = &self.objects[object];
        let placed = &source.instances[instance];
        let transform = placed.transform();
        let mut volumes = Vec::with_capacity(source.volumes.len());
        for volume in &source.volumes {
            let mut copied = volume.clone();
            copied.transform = transform.then(copied.transform);
            copied.source_transform = Transform3d::IDENTITY;
            copied.region_overrides.extruder = volume_extruder(volume, source);
            volumes.push(copied);
        }
        Ok(Member {
            instance_transform: transform,
            printable: placed.printable(),
            auto_drop: placed.auto_drop(),
            volumes,
            metadata: self
                .object_metadata(object)
                .into_iter()
                .map(|item| (item.key, item.value))
                .collect(),
            layer_ranges: source.layer_config_ranges.clone(),
            brim_points: source.brim_points.clone(),
            source_model_path: source.source_model_path.clone(),
        })
    }

    fn build_assembly(
        &self,
        members: &[Member],
        identify_id: u32,
    ) -> Result<ProjectObject, SliceError> {
        let merged = merge_members(members)?;
        let mut volumes = merged.volumes;
        volumes.sort_by_key(volume_sort_key);
        let (min, max) = assembly_bounds(&volumes);
        let center = assembly_center(min, max);
        let auto_drop = members.iter().all(|member| member.auto_drop);
        let z_shift = if auto_drop && min[2].is_finite() {
            -min[2]
        } else {
            0.0
        };
        shift_volumes(&mut volumes, center);
        let transform = Transform3d::IDENTITY.pretranslated(Point3d::new(
            center[0],
            center[1],
            center[2] + z_shift,
        ));
        let brim_points = local_brim_points(merged.brim_points, transform);
        let (object_id, volume_id) = (
            self.next_assemble_object_id(),
            self.next_assemble_volume_id(),
        );
        assign_volume_ids(&mut volumes, volume_id);
        let mut instance = ProjectInstance::new(
            [object_id, 0, identify_id],
            members.iter().all(|member| member.printable),
            auto_drop,
            transform,
        );
        instance.set_assemble((transform, [0.0; 3]));
        let mut assembly = ProjectObject::new(
            members[0].source_model_path.clone(),
            object_id,
            (
                "Assembly".to_owned(),
                String::new(),
                merged.object_overrides,
                merged.region_overrides,
            ),
            volumes,
            vec![instance],
        );
        assembly.config_edits = merged.config_edits;
        assembly.layer_config_ranges = merged.layer_ranges;
        assembly.brim_points = brim_points;
        Ok(assembly)
    }

    fn next_assemble_object_id(&self) -> u32 {
        self.objects
            .iter()
            .map(ProjectObject::id)
            .max()
            .unwrap_or_default()
            .saturating_add(1)
    }

    fn next_assemble_volume_id(&self) -> u32 {
        self.objects
            .iter()
            .flat_map(ProjectObject::volumes)
            .map(ProjectVolume::id)
            .max()
            .unwrap_or_default()
            .saturating_add(1)
    }

    fn install_assembly(&mut self, plan: MemberPlan, assembly: ProjectObject) {
        let removed: BTreeSet<usize> = plan.removed_whole.into_iter().collect();
        let removed_ids = removed
            .iter()
            .map(|&object| self.objects[object].id())
            .collect::<BTreeSet<_>>();
        let object_id = assembly.id();
        let mut remaining = Vec::with_capacity(self.objects.len() - removed.len() + 1);
        for (index, mut object) in std::mem::take(&mut self.objects).into_iter().enumerate() {
            if removed.contains(&index) {
                continue;
            }
            if let Some(selected) = plan.partial_removals.get(&index) {
                remove_partial_instances(&mut object, selected);
            }
            remaining.push(object);
        }
        remaining.push(assembly);
        self.objects = remaining;
        for model in &mut self.models {
            model.object_ids.retain(|id| !removed_ids.contains(id));
        }
        if let Some(model) = self.models.first_mut() {
            model.object_ids.push(object_id);
        }
    }
}
