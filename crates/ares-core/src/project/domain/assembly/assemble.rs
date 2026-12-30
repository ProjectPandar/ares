use super::super::ProjectModel;
use super::{Project, ProjectInstance, ProjectObject, Transform3d, set_volume_extruder};
use crate::SliceError;
use crate::project::domain::object_id::ObjectIdCounter;

impl Project {
    pub(crate) fn is_cli_assembled(&self) -> bool {
        !self.cli_assembled_plate_entries.is_empty()
    }

    pub(crate) fn cli_assembled_plate_contained(&self, plate: usize) -> bool {
        self.is_cli_assembled()
            && self
                .cli_assembled_plate_contained
                .get(plate)
                .copied()
                .unwrap_or(false)
    }

    pub(crate) fn assemble_cli(&mut self) -> Result<(), SliceError> {
        if self.objects.is_empty() {
            return Err(SliceError::InvalidInput(
                "Invalid params: --assemble needs at least one input model.".to_owned(),
            ));
        }
        self.assemble_loaded_archive()
    }

    /// Mirrors `bbs_3mf.cpp:2360-2374` for saved BBL 3MF inputs before `--assemble`:
    /// fills empty `source_file`/`source_object_id`/`source_volume_id` only on `ModelPart`
    /// volumes so modifier/negative volumes do not gain fabricated provenance.
    pub(in crate::project) fn normalize_saved_3mf_for_assemble(&mut self, filename: &str) {
        for (object_index, object) in self.objects.iter_mut().enumerate() {
            normalize_saved_object(object, filename, object_index);
        }
    }

    /// Mirrors `bbs_3mf.cpp:2337-2358` for non-BBL 3MF inputs before `--assemble`:
    /// sets `source_file`/`source_offset` and folds a sole volume's centering
    /// shift into the instance transform so `--assemble` inherits an identity
    /// volume matrix centered at the origin.
    pub(in crate::project) fn normalize_plain_3mf_for_assemble(&mut self, filename: &str) {
        for object in &mut self.objects {
            normalize_plain_object(object, filename);
        }
    }

    pub(crate) fn assemble_loaded_archive(&mut self) -> Result<(), SliceError> {
        // Assembly constructs Model m, one ModelObject and one ModelInstance
        // after the plate list (`OrcaSlicer.cpp:4882-4893`).
        let assembled_label = ObjectIdCounter::loaded(self.cli_loaded_object_id)
            .assemble_label(self.cli_saved_plate_count);
        let plate_count = self.plates.len().max(1);
        let owner_index = match self.import_scope {
            super::super::ImportScope::Plate(id) if (1..=plate_count as u32).contains(&id) => {
                Some((id - 1) as usize)
            }
            _ => super::super::placement::geometric_plate_index(self, 0, 0)
                .filter(|&index| index < plate_count),
        };
        let owner_plate = owner_index.map(|index| index as u32 + 1);
        // `OrcaSlicer.cpp:4911-4935` keeps `partplate_list`'s pre-assemble
        // `obj_to_instance_set`, which `PartPlate::duplicate_all_instance`
        // (`PartPlate.cpp:4785-4821`) iterates under `--repetitions`.
        self.cli_assembled_plate_entries = owner_index
            .map(|index| self.plate_entries(index))
            .unwrap_or_default();
        self.cli_assembled_plate_contained = crate::plater::pre_assemble_plate_containment(self)?;
        let mut volumes = Vec::new();
        for source in std::mem::take(&mut self.objects) {
            let extruder = source.region_overrides.extruder.map_or(0, |value| value.0);
            for mut volume in source.volumes {
                volume.id = volumes.len() as u32;
                volume.reset_live_mesh_preparation();
                set_volume_extruder(&mut volume, extruder);
                volumes.push(volume);
            }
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
                    if Some(id) == owner_plate {
                        vec![identity]
                    } else {
                        Vec::new()
                    },
                )
            })
            .collect();
        self.replace_plates(plates);
        // OrcaSlicer.cpp:4911-4935 keeps partplate_list metadata (such as bed_type)
        // when collapsing m_models[0]; clear only stale pre-assemble instance links.
        for plate in &mut self.documents.model_settings.plates {
            plate.model_instances.clear();
        }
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

fn normalize_saved_object(object: &mut ProjectObject, filename: &str, object_index: usize) {
    for (volume_index, volume) in object.volumes.iter_mut().enumerate() {
        if volume.volume_type() != crate::ProjectVolumeType::ModelPart
            || !volume.source_provenance.input_file.is_empty()
        {
            continue;
        }
        volume.source_provenance.input_file = filename.to_owned();
        if volume.source_provenance.object_index < 0 {
            volume.source_provenance.object_index = object_index as i32;
        }
        if volume.source_provenance.volume_index < 0 {
            volume.source_provenance.volume_index = volume_index as i32;
        }
    }
}

fn normalize_plain_object(object: &mut ProjectObject, filename: &str) {
    let single = object.volumes.len() == 1;
    let mut instance_shift = None;
    for volume in &mut object.volumes {
        instance_shift = normalize_plain_volume(volume, filename, single).or(instance_shift);
    }
    let Some(shift) = instance_shift else {
        return;
    };
    let delta = crate::Point3d::new(shift[0], shift[1], shift[2]);
    for instance in &mut object.instances {
        instance.transform = instance.transform.pretranslated(delta);
    }
}

fn normalize_plain_volume(
    volume: &mut crate::ProjectVolume,
    filename: &str,
    single: bool,
) -> Option<[f64; 3]> {
    if volume.source_provenance.input_file.is_empty() {
        volume.source_provenance.input_file = filename.to_owned();
    }
    let shift = volume.local_mesh_center_shift();
    if volume.source_provenance.offset == [None, None, None] {
        volume.source_provenance.offset = [Some(shift[0]), Some(shift[1]), Some(shift[2])];
    }
    if single && shift != [0.0, 0.0, 0.0] {
        volume.mesh_preparation.init_shift = crate::Point3d::new(0.0, 0.0, 0.0);
        return Some(shift);
    }
    None
}
