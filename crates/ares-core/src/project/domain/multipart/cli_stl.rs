use super::{Project, ProjectInstance, ProjectObject, ProjectVolume, stl_object};
use crate::{
    AmfLoadError, SliceError,
    project::domain::{ImportedStl, object_id::ObjectIdCounter},
};
use std::collections::BTreeMap;

/// One model read before plate selection (OrcaSlicer.cpp:1724–1768,6441–6446).
pub enum CliModel {
    Stl(Box<ImportedStl>),
    Obj(Box<ProjectVolume>),
    Amf(Vec<ProjectObject>),
    Drc(Box<ProjectVolume>),
    Plain(Vec<ProjectObject>),
    Saved(Box<Project>),
}

impl From<ImportedStl> for CliModel {
    fn from(model: ImportedStl) -> Self {
        Self::Stl(Box::new(model))
    }
}

impl Project {
    pub fn into_cli_plain_objects(mut self, name: &str) -> Vec<ProjectObject> {
        self.ensure_import_objects_on_bed();
        for object in &mut self.objects {
            object.source_model_path = name.to_owned();
        }
        self.objects
    }
}

impl CliModel {
    pub fn obj(input: &[u8], name: &str) -> Result<Self, SliceError> {
        let volume = crate::project::obj::read(input, name).map_err(SliceError::model_read)?;
        Ok(Self::Obj(Box::new(volume)))
    }

    pub fn obj_with_mtl(
        input: &[u8],
        name: &str,
        resolve_mtl: impl Fn(&str, &str) -> crate::MtlLookup,
    ) -> Result<Self, SliceError> {
        let loaded =
            crate::project::obj::load(input, name, &resolve_mtl).map_err(SliceError::model_read)?;
        Ok(Self::Obj(Box::new(loaded.volume)))
    }

    pub fn amf(input: &[u8], name: &str) -> Result<(Self, bool), SliceError> {
        Self::amf_with_diagnostic(input, name).map_err(|error| {
            SliceError::model_read(SliceError::InvalidInput(error.stderr_message().to_owned()))
        })
    }

    pub fn amf_with_diagnostic(input: &[u8], name: &str) -> Result<(Self, bool), AmfLoadError> {
        let (objects, use_inches) = crate::project::amf::read(input, name)?;
        Ok((Self::Amf(objects), use_inches))
    }

    pub fn drc(input: &[u8], name: &str) -> Result<Self, SliceError> {
        let volume = crate::project::drc::read(input, name).map_err(SliceError::model_read)?;
        Ok(Self::Drc(Box::new(volume)))
    }

    pub fn plain_3mf(input: &[u8], name: &str, first: bool) -> Result<Self, SliceError> {
        Self::plain_3mf_selected(input, name, first, None)
    }

    pub fn plain_3mf_selected(
        input: &[u8],
        name: &str,
        first: bool,
        selection: Option<u32>,
    ) -> Result<Self, SliceError> {
        // Native reports an archive-open failure as a model read failure:
        // `bbs_3mf.cpp:1842-1844` returns false, `Model.cpp:557-558` throws,
        // and `OrcaSlicer.cpp:1999-2002` catches it as CLI_DATA_FILE_ERROR.
        let saved =
            crate::project::load::is_bbl_family_archive(input).map_err(SliceError::model_read)?;
        if saved {
            if !first {
                crate::project::load::read_cli_geometry(input, name, false)?;
                return Err(SliceError::FileListInvalidOrder);
            }
            let (mut project, _) =
                crate::project::load_project_for_profiles(input).map_err(SliceError::model_read)?;
            if let Some(plate) = selection.filter(|&plate| plate > 0) {
                project.prepare_import_scope(Some(plate));
            }
            return Ok(Self::Saved(Box::new(project)));
        }
        if first {
            let (mut project, _) =
                crate::project::load_project_for_profiles(input).map_err(SliceError::model_read)?;
            project.ensure_import_objects_on_bed();
            if let Some(plate) = selection.filter(|&plate| plate > 0) {
                project.prepare_import_scope(Some(plate));
            }
            return Ok(Self::Saved(Box::new(project)));
        }
        let mut model = crate::project::load::read_cli_geometry(input, name, false)?;
        for object in &mut model.objects {
            object.source_model_path = name.to_owned();
        }
        Ok(Self::Plain(model.objects))
    }

    pub fn print_info_text(&self, filename: &str) -> Result<String, SliceError> {
        let mut text = String::new();
        match self {
            Self::Saved(project) => {
                for object in project.objects() {
                    text.push_str(&object.print_info_for_source(filename)?);
                }
            }
            Self::Plain(objects) | Self::Amf(objects) => {
                for object in objects {
                    text.push_str(&object.print_info_for_source(filename)?);
                }
            }
            Self::Stl(stl) => text.push_str(&stl.print_info_text()?),
            Self::Obj(volume) | Self::Drc(volume) => {
                let object = mesh_object(
                    volume.as_ref().clone(),
                    volume.on_bed_transform(),
                    true,
                    true,
                );
                text.push_str(&object.print_info_for_source(filename)?);
            }
        }
        Ok(text)
    }

    fn append(self, objects: &mut Vec<ProjectObject>) {
        match self {
            Self::Stl(model) => append_stl(*model, objects),
            Self::Amf(model) => objects.extend(model),
            Self::Plain(model) => objects.extend(model),
            Self::Saved(_) => unreachable!("saved project must be first"),
            Self::Obj(volume) | Self::Drc(volume) => {
                let transform = volume.on_bed_transform();
                objects.push(mesh_object(*volume, transform, true, true));
            }
        }
    }
}

fn append_stl(model: ImportedStl, objects: &mut Vec<ProjectObject>) {
    let transform = model.ground_transform();
    let count = usize::from(model.cli_clone_count);
    let primary_printable = model.instance_printable;
    let primary_auto_drop = model.instance_auto_drop;
    let extras: Vec<_> = model
        .extra_instance_transforms()
        .iter()
        .enumerate()
        .map(|(index, &transform)| {
            (
                transform,
                model.extra_instance_printable[index],
                model.extra_instance_auto_drop[index],
            )
        })
        .collect();
    let filament_slot = model.cli_filament_slot;
    for (copy, volume) in std::iter::repeat_n(model.volume, count).enumerate() {
        let mut object = mesh_object(volume, transform, primary_printable, primary_auto_drop);
        for &(extra, printable, auto_drop) in &extras {
            object
                .instances
                .push(ProjectInstance::new([1, 0, 0], printable, auto_drop, extra));
        }
        object.region_overrides.extruder = filament_slot;
        if count > 1 {
            object.name = format!("{}_{}", object.name, copy + 1);
        }
        objects.push(object);
    }
}

fn mesh_object(
    volume: ProjectVolume,
    transform: crate::Transform3d,
    printable: bool,
    auto_drop: bool,
) -> ProjectObject {
    let name = volume.name.clone();
    let mut object = stl_object(&name, 0, volume);
    object.instances.push(ProjectInstance::new(
        [1, 0, 0],
        printable,
        auto_drop,
        transform,
    ));
    object
}

impl Project {
    pub(crate) fn from_cli_stl_models(models: Vec<ImportedStl>) -> Self {
        Self::from_cli_models(models.into_iter().map(Into::into).collect())
    }

    pub(crate) fn from_cli_models(mut models: Vec<CliModel>) -> Self {
        if matches!(models.first(), Some(CliModel::Saved(_))) {
            let CliModel::Saved(project) = models.remove(0) else {
                unreachable!();
            };
            return Self::merge_saved_project(*project, models);
        }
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
                CliModel::Obj(_) | CliModel::Amf(_) | CliModel::Drc(_) => {}
                CliModel::Saved(_) => unreachable!("saved project must be first"),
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

    fn merge_saved_project(mut project: Self, models: Vec<CliModel>) -> Self {
        if models.is_empty() {
            return project;
        }
        project.merged_saved_first = true;
        let (width, depth) = crate::project::plate_dimensions(project.settings());
        let height = project.settings().printer.remaining.printable_height.0 as i32;
        project.merged_saved_plate_size = project
            .documents()
            .bbl_family_3mf
            .then_some([width, depth, height]);
        // `Model::add_object` clones saved objects without carrying per-plate custom G-code.
        project.plates_custom_gcodes.clear();
        let count = models.len() as u32 + 1;
        let saved_object_ids: Vec<u32> = project.objects.iter().map(|object| object.id).collect();
        let saved_plates: Vec<Vec<[u32; 3]>> = project
            .plates
            .iter()
            .map(|plate| plate.instances().to_vec())
            .collect();
        let mut objects = std::mem::take(&mut project.objects);
        let mut clones = 0;
        for model in models {
            if let CliModel::Stl(stl) = &model {
                clones += u32::from(stl.cli_clone_count - 1);
            }
            model.append(&mut objects);
        }
        // The saved project is the first positional archive (`OrcaSlicer.cpp:1724-1768`);
        // its loaded objects keep their archive roles while appended fresh models
        // receive merged model identifiers.
        let mut labels = ObjectIdCounter::cli_merge(count, &objects, clones, Some(0));
        labels.add_import_skips(project.import_skipped_ids);
        let saved_count = saved_object_ids.len();
        let mut new_identities = Vec::with_capacity(objects.len());
        let mut volume_id = 0;
        for (index, object) in objects.iter_mut().enumerate() {
            let saved = index < saved_count;
            object.id = index as u32 + 1;
            labels.add_object_volumes(object.volumes.len());
            for volume in &mut object.volumes {
                volume.id = volume_id;
                volume.mesh_preparation.key = volume_id as i32;
                volume_id += 1;
            }
            let mut identities = Vec::with_capacity(object.instances.len());
            for (i, instance) in object.instances.iter_mut().enumerate() {
                let preserved = saved.then(|| instance.saved_identify_id()).flatten();
                let allocated = labels.add_instance();
                let label = preserved.unwrap_or(allocated);
                let identity = [object.id, i as u32, label];
                *instance = ProjectInstance::new(
                    identity,
                    instance.printable,
                    instance.auto_drop,
                    instance.transform,
                );
                identities.push(identity);
            }
            labels.add_layer_height_profile();
            object.import_instances.clone_from(&object.instances);
            new_identities.push(identities);
        }
        let saved_count = saved_object_ids.len();
        project.objects = objects;
        let old_to_new: BTreeMap<u32, usize> = saved_object_ids
            .iter()
            .enumerate()
            .map(|(index, &id)| (id, index))
            .collect();
        let mut plates: Vec<Vec<[u32; 3]>> = saved_plates
            .iter()
            .map(|instances| {
                instances
                    .iter()
                    .filter_map(|instance| {
                        let index = *old_to_new.get(&instance[0])?;
                        new_identities
                            .get(index)?
                            .get(instance[1] as usize)
                            .copied()
                    })
                    .collect()
            })
            .collect();
        if plates.is_empty() {
            project.initialize_plate(new_identities.iter().flatten().copied().collect());
        } else {
            plates[0].extend(new_identities[saved_count..].iter().flatten().copied());
            for (index, instances) in plates.into_iter().enumerate() {
                project.replace_plate_instances(index, instances);
            }
        }
        project
    }
}
