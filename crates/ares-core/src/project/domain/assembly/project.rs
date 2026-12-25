//! `--assemble` of one loaded 3MF and the fixed plates of an assemble list.

use super::{object, set_volume_extruder};
use crate::{
    SliceError,
    project::domain::{
        Point3d, Project, ProjectModel, Transform3d, object_id::ObjectIdCounter, plate_selection,
    },
};

impl Project {
    /// Merges the objects of the selected plate, or of every plate, into one object
    /// (`OrcaSlicer.cpp:4922-4936`) and repeats it on that plate.
    pub(crate) fn assemble_loaded_archive(
        &mut self,
        selected: Option<u32>,
        duplicate_count: u32,
    ) -> Result<(), SliceError> {
        self.validate_plate_selection(selected.map_or(0, |plate| plate as i32), true)?;
        self.prepare_import_scope(selected);
        let mut ids = ObjectIdCounter::assembled_archive(self);
        let label = ids.assembled_instance();
        let plate = selected.map_or(0, |plate| plate as usize - 1);
        // The plate keeps the entries of the objects it loaded with, and each of them repeats an
        // object (`PartPlate::duplicate_all_instance`, `PartPlate.cpp:4785-4821`).
        let entries = self.plates.get(plate).map_or(0, |plate| {
            let entries = plate.instances().iter();
            entries.filter(|&&[_, instance, _]| instance == 0).count() as u32
        });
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
        let volume_count = volumes.len();
        self.objects.push(object(
            [1, 0, label],
            "Assembly".into(),
            volumes,
            Default::default(),
        ));
        ids.start_duplicates();
        for copy in 2..=1 + entries * duplicate_count {
            let (entry, index) = ((copy - 2) / duplicate_count, (copy - 2) % duplicate_count);
            let mut object = self.objects[entry as usize].clone();
            object.id = copy;
            object.name = format!("{}_{}", object.name, index + 1);
            for (volume, id) in object
                .volumes
                .iter_mut()
                .zip((copy - 1) * volume_count as u32..)
            {
                volume.id = id;
                volume.mesh_preparation.key = id as i32;
            }
            let label = ids.add_duplicate(volume_count);
            object.instances = vec![object.instances[0].copy_with_identity([copy, 0, label])];
            object.import_instances.clone_from(&object.instances);
            self.objects.push(object);
        }
        let identities: Vec<_> = self
            .objects
            .iter()
            .map(|object| [object.id, 0, object.instances[0].labeled_id()])
            .collect();
        self.models = vec![ProjectModel::new(
            String::new(),
            (1..=self.objects.len() as u32).collect(),
        )];
        if self.plates.is_empty() {
            self.initialize_plate(Vec::new());
        }
        for index in 0..self.plates.len() {
            self.replace_plate_instances(index, Vec::new());
        }
        self.replace_plate_instances(plate, identities);
        for plate in &mut self.documents.model_settings.plates {
            plate.model_instances.clear();
        }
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
