use super::{Project, ProjectInstance, ProjectObject, ProjectVolume, stl_object};
use crate::{
    SliceError,
    project::domain::{ImportedStl, object_id::ObjectIdCounter},
};

/// One model read before plate selection (OrcaSlicer.cpp:1724–1768,6441–6446).
pub enum CliModel {
    Stl(Box<ImportedStl>),
    Obj(Box<ProjectVolume>),
    Plain(Vec<ProjectObject>),
}

impl From<ImportedStl> for CliModel {
    fn from(model: ImportedStl) -> Self {
        Self::Stl(Box::new(model))
    }
}

impl CliModel {
    pub fn obj(input: &[u8], name: &str) -> Result<Self, SliceError> {
        let volume = crate::project::obj::read(input, name).map_err(SliceError::model_read)?;
        Ok(Self::Obj(Box::new(volume)))
    }

    pub fn plain_3mf(input: &[u8], name: &str, first: bool) -> Result<Self, SliceError> {
        let mut model = crate::project::load::read_cli_geometry(input, name, first)?;
        for object in &mut model.objects {
            object.source_model_path = name.to_owned();
        }
        Ok(Self::Plain(model.objects))
    }

    fn append(self, objects: &mut Vec<ProjectObject>) {
        match self {
            Self::Stl(model) => append_stl(*model, objects),
            Self::Plain(model) => objects.extend(model),
            Self::Obj(volume) => {
                let transform = volume.on_bed_transform();
                objects.push(mesh_object(*volume, transform));
            }
        }
    }
}

fn append_stl(model: ImportedStl, objects: &mut Vec<ProjectObject>) {
    let transform = model.ground_transform();
    let count = usize::from(model.cli_clone_count);
    let extras = model.extra_instance_transforms().to_vec();
    for (copy, volume) in std::iter::repeat_n(model.volume, count).enumerate() {
        let mut object = mesh_object(volume, transform);
        for extra in &extras {
            object
                .instances
                .push(ProjectInstance::new([1, 0, 0], true, true, *extra));
        }
        object.region_overrides.extruder = model.cli_filament_slot;
        if count > 1 {
            object.name = format!("{}_{}", object.name, copy + 1);
        }
        objects.push(object);
    }
}

fn mesh_object(volume: ProjectVolume, transform: crate::Transform3d) -> ProjectObject {
    let name = volume.name.clone();
    let mut object = stl_object(&name, 0, volume);
    object
        .instances
        .push(ProjectInstance::new([1, 0, 0], true, true, transform));
    object
}

impl Project {
    pub(crate) fn from_cli_stl_models(models: Vec<ImportedStl>) -> Self {
        Self::from_cli_models(models.into_iter().map(Into::into).collect())
    }

    pub(crate) fn from_cli_models(mut models: Vec<CliModel>) -> Self {
        if models.len() == 1 {
            match models.pop().unwrap() {
                CliModel::Stl(model)
                    if model.cli_clone_count == 1
                        && model.extra_instance_transforms().is_empty() =>
                {
                    return Self::from_imported_stl(*model, Default::default(), Default::default());
                }
                model => models.push(model),
            }
        }
        let count = models.len() as u32;
        let mut objects = Vec::with_capacity(models.len());
        let mut first_archive = None;
        let mut clones = 0;
        for (index, model) in models.into_iter().enumerate() {
            match &model {
                CliModel::Stl(stl) => clones += u32::from(stl.cli_clone_count - 1),
                CliModel::Plain(_) => {
                    first_archive.get_or_insert(index as u32);
                }
                CliModel::Obj(_) => {}
            }
            model.append(&mut objects);
        }
        // OrcaSlicer.cpp:1940–1967,4039–4056 clones within each input first.
        // Only a single input keeps its original instance ID.
        let (mut labels, mut original_label) = if count == 1 {
            let (labels, first) = ObjectIdCounter::cli_stl_read();
            (labels, Some(first))
        } else {
            (
                ObjectIdCounter::cli_merge(count, &objects, clones, first_archive),
                None,
            )
        };
        let mut instances = Vec::with_capacity(objects.len());
        let mut volume_id = 0;
        for (index, object) in objects.iter_mut().enumerate() {
            object.id = index as u32 + 1;
            if original_label.is_none() {
                labels.add_object_volumes(object.volumes.len());
            }
            for volume in &mut object.volumes {
                volume.id = volume_id;
                volume.mesh_preparation.key = volume_id as i32;
                volume_id += 1;
            }
            for (i, instance) in object.instances.iter_mut().enumerate() {
                let label = original_label
                    .filter(|_| i == 0)
                    .unwrap_or_else(|| labels.add_instance());
                let identity = [object.id, i as u32, label];
                *instance = ProjectInstance::new(
                    identity,
                    instance.printable,
                    instance.auto_drop,
                    instance.transform,
                );
                instances.push(identity);
            }
            if original_label.take().is_none() {
                labels.add_layer_height_profile();
            }
            object.import_instances.clone_from(&object.instances);
        }
        let name = objects[0].source_model_path.clone();
        let mut project = Self::from_stl_objects(&name, objects);
        project.initialize_plate(instances);
        project
    }
}
