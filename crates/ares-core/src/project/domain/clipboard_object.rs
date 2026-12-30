//! The selection clipboard's object snapshot (`Selection::copy_to_clipboard`,
//! `GUI/Selection.cpp:2127-2159`) and paste (`Model::add_object(*clip)`,
//! `libslic3r/Model.cpp:649-670`).

use super::{InstancePvs, Project, ProjectInstance, ProjectObject, Transform3d};
use crate::OrcaInt;

impl Project {
    /// Stage 1: the fresh clipboard object with the source's copied fields, only the selected
    /// instances in index order, and the fresh-object defaults (module empty, cut id invalid,
    /// auto-drop true).
    pub(crate) fn clipboard_object(&self, source: usize, instances: &[usize]) -> ProjectObject {
        let source_object = &self.objects[source];
        let mut copied = source_object.clone();
        // `dst_object->config.assign_config(src_object->config)` (Selection.cpp:2140): every key.
        copied.config_edits = self
            .object_metadata(source)
            .into_iter()
            .map(|item| (item.key, Some(item.value)))
            .collect();
        copied.module.clear();
        copied.cut_identity = None;
        copied.backup_id = None;
        copied.multi_groove = false;
        copied.instances = instances
            .iter()
            .map(|&index| {
                let mut instance = source_object.instances[index].clone();
                instance.auto_drop = true;
                instance.print_volume_state = InstancePvs::Inside;
                instance
            })
            .collect();
        copied.import_instances = copied.instances.clone();
        copied
    }

    /// Stage 2: append `snapshot` under fresh object, volume and identify ids, with the default
    /// `extruder = 1` when missing or zero.
    pub(crate) fn append_clipboard_object(
        &mut self,
        snapshot: &ProjectObject,
        identify_base: u32,
    ) -> usize {
        let mut clone = snapshot.clone();
        if clone
            .region_overrides
            .extruder
            .as_ref()
            .is_none_or(|extruder| extruder.0 == 0)
        {
            clone.region_overrides.extruder = Some(OrcaInt(1));
        }
        let object_id = self.allocate_object_id();
        let first_volume_id = self.allocate_volume_ids(clone.volumes.len());
        for (index, volume) in clone.volumes.iter_mut().enumerate() {
            volume.id = first_volume_id.saturating_add(index as u32);
            volume.reset_live_mesh_preparation();
        }
        clone.id = object_id;
        clone.instances = clone
            .instances
            .iter()
            .enumerate()
            .map(|(index, instance)| {
                instance.copy_with_identity([
                    object_id,
                    instance.instance_id(),
                    identify_base.saturating_add(index as u32),
                ])
            })
            .collect();
        clone.import_instances = clone.instances.clone();
        self.objects.push(clone);
        if let Some(model) = self.models.first_mut() {
            model.object_ids.push(object_id);
        }
        self.objects.len() - 1
    }

    /// Places a pasted object: every instance takes the one `displacement` offset
    /// (`Selection.cpp:3343-3349`) and its assemble transformation becomes the new transformation.
    pub(crate) fn place_clipboard_object(&mut self, object: usize, displacement: [f64; 3]) {
        let instances: Vec<ProjectInstance> = self.objects[object]
            .instances
            .iter()
            .map(|instance| {
                let transform = with_offset(instance.transform(), displacement);
                let assemble_offset = instance
                    .assemble()
                    .map_or([0.0, 0.0, 0.0], |(_, offset)| offset);
                let mut placed = instance.clone();
                placed.transform = transform;
                placed.set_assemble((transform, assemble_offset));
                placed
            })
            .collect();
        self.objects[object].instances = instances;
        self.objects[object].import_instances = self.objects[object].instances.clone();
    }
}

fn with_offset(transform: Transform3d, offset: [f64; 3]) -> Transform3d {
    let mut rows = *transform.as_matrix();
    rows[0][3] = offset[0];
    rows[1][3] = offset[1];
    rows[2][3] = offset[2];
    Transform3d::from_rows(rows)
}
