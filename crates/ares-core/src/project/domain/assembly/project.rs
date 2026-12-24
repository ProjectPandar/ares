//! `--assemble` of one loaded 3MF and the fixed plates of an assemble list.

use super::{object, set_volume_extruder};
use crate::{
    SliceError,
    project::domain::{
        Point3d, Project, ProjectModel, Transform3d, object_id::ObjectIdCounter, plate_selection,
    },
};

impl Project {
    pub(crate) fn assemble_loaded_archive(&mut self) -> Result<(), SliceError> {
        let identity = [
            1,
            0,
            ObjectIdCounter::assembled_archive(self).assembled_instance(),
        ];
        let mut volumes = Vec::new();
        for source in std::mem::take(&mut self.objects) {
            let extruder = source.region_overrides.extruder.map_or(0, |value| value.0);
            for mut volume in source.volumes {
                volume.id = volumes.len() as u32;
                volume.mesh_preparation.key = volume.id as i32;
                set_volume_extruder(&mut volume, extruder);
                volumes.push(volume);
            }
        }
        if volumes.is_empty() {
            return Err(SliceError::InvalidInput(
                "--assemble needs at least one input model".into(),
            ));
        }
        self.objects.push(object(
            identity,
            "Assembly".into(),
            volumes,
            Default::default(),
        ));
        self.models = vec![ProjectModel::new(String::new(), vec![1])];
        self.initialize_plate(vec![identity]);
        self.documents.model_settings.plates.clear();
        self.documents.plate_documents.clear();
        self.documents.has_painted_layer_height_profile = false;
        self.plates_custom_gcodes.clear();
        Ok(())
    }

    pub(crate) fn place_fixed_assembly_plates(&mut self, arranged: &[usize]) {
        let (cols, dimensions) = (
            plate_selection::compute_colum_count(self.plates.len()),
            plate_selection::plate_dimensions(&self.settings),
        );
        for (index, plate) in self.plates.iter().enumerate() {
            if arranged.contains(&index) {
                continue;
            }
            let (x, y) = plate_selection::plate_origin_at(index, cols, dimensions);
            for &[id, _, _] in plate.instances() {
                let object = &mut self.objects[id as usize - 1];
                object.instances[0].transform =
                    Transform3d::IDENTITY.pretranslated(Point3d::new(x, y, 0.0));
                object.import_instances.clone_from(&object.instances);
            }
        }
    }
}
