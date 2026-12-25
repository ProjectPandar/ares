use super::super::ProjectModel;
use super::{Project, ProjectInstance, ProjectObject, Transform3d, set_volume_extruder};
use crate::SliceError;
use crate::project::domain::object_id::ObjectIdCounter;

impl Project {
    pub(crate) fn is_cli_assembled(&self) -> bool {
        !self.cli_assembled_plate_entries.is_empty()
    }

    pub(crate) fn assemble_cli(&mut self) -> Result<(), SliceError> {
        if self.objects.is_empty() {
            return Err(SliceError::InvalidInput(
                "Invalid params: --assemble needs at least one input model.".to_owned(),
            ));
        }
        self.assemble_loaded_archive()
    }

    pub(crate) fn assemble_loaded_archive(&mut self) -> Result<(), SliceError> {
        // Assembly constructs Model m, one ModelObject and one ModelInstance
        // after the plate list (`OrcaSlicer.cpp:4882-4893`).
        let assembled_label = ObjectIdCounter::loaded(self.cli_loaded_object_id)
            .assemble_label(self.cli_saved_plate_count);
        let plate_count = self.plates.len().max(1);
        let owner_plate = match self.import_scope {
            super::super::ImportScope::Plate(id) if (1..=plate_count as u32).contains(&id) => id,
            _ => 1,
        };
        // `OrcaSlicer.cpp:4911-4935` keeps `partplate_list`'s pre-assemble
        // `obj_to_instance_set`, which `PartPlate::duplicate_all_instance`
        // (`PartPlate.cpp:4785-4821`) iterates under `--repetitions`.
        self.cli_assembled_plate_entries = self.plate_entries((owner_plate - 1) as usize);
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
        let identity = [1, 0, assembled_label];
        self.objects.push(ProjectObject::new(
            String::new(),
            1,
            (
                "Assembly".into(),
                String::new(),
                Default::default(),
                Default::default(),
            ),
            volumes,
            vec![ProjectInstance::new(
                identity,
                true,
                true,
                Transform3d::IDENTITY,
            )],
        ));
        self.models = vec![ProjectModel::new(String::new(), vec![1])];
        // OrcaSlicer.cpp:4911-4935 replaces m_models[0] without shrinking partplate_list;
        // a single-plate import keeps the assembled object on the selected plate.
        let plates = (1..=plate_count as u32)
            .map(|id| {
                super::super::PlateMetadata::new(
                    id,
                    if id == owner_plate {
                        vec![identity]
                    } else {
                        Vec::new()
                    },
                )
            })
            .collect();
        self.replace_plates(plates);
        self.documents.model_settings.plates.clear();
        self.documents.plate_documents.clear();
        self.documents.has_painted_layer_height_profile = false;
        self.plates_custom_gcodes.clear();
        Ok(())
    }

    fn plate_entries(&self, plate_index: usize) -> Vec<(usize, usize)> {
        let Some(plate) = self.plates.get(plate_index) else {
            return Vec::new();
        };
        let entries: std::collections::BTreeSet<(usize, usize)> = plate
            .instances()
            .iter()
            .filter_map(|entry| {
                let obj_idx = self.objects.iter().position(|o| o.id == entry[0])?;
                let inst_idx = self.objects[obj_idx]
                    .instances
                    .iter()
                    .position(|i| i.instance_id == entry[1])?;
                Some((obj_idx, inst_idx))
            })
            .collect();
        entries.into_iter().collect()
    }
}
