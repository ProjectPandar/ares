use super::{PlateMetadata, Project, ProjectInstance, ProjectObject, ProjectVolume, stl_object};
use crate::{
    AmfLoadError, OrcaInt, SliceError,
    project::{
        domain::{ImportedStl, object_id::ObjectIdCounter},
        model_settings::PlateSettings,
    },
};

/// One model read before plate selection (OrcaSlicer.cpp:1724–1768,6441–6446).
pub enum CliModel {
    Stl(Box<ImportedStl>),
    Obj(Box<ProjectVolume>, Option<OrcaInt>),
    Amf(Vec<ProjectObject>, Option<OrcaInt>),
    Drc(Box<ProjectVolume>, Option<OrcaInt>),
    Plain(Box<Project>, Option<OrcaInt>),
    Saved(Box<Project>),
}

impl From<ImportedStl> for CliModel {
    fn from(model: ImportedStl) -> Self {
        Self::Stl(Box::new(model))
    }
}

impl CliModel {
    pub fn obj(input: &[u8], name: &str) -> Result<Self, SliceError> {
        let volume = crate::project::obj::read(input, name).map_err(SliceError::model_read)?;
        Ok(Self::Obj(Box::new(volume), None))
    }

    pub fn obj_with_mtl(
        input: &[u8],
        name: &str,
        resolve_mtl: impl Fn(&str, &str) -> crate::MtlLookup,
    ) -> Result<Self, SliceError> {
        let loaded =
            crate::project::obj::load(input, name, &resolve_mtl).map_err(SliceError::model_read)?;
        Ok(Self::Obj(Box::new(loaded.volume), None))
    }

    pub fn amf(input: &[u8], name: &str) -> Result<(Self, bool), SliceError> {
        Self::amf_with_diagnostic(input, name).map_err(|error| {
            SliceError::model_read(SliceError::InvalidInput(error.stderr_message().to_owned()))
        })
    }

    pub fn amf_with_diagnostic(input: &[u8], name: &str) -> Result<(Self, bool), AmfLoadError> {
        let (objects, use_inches) = crate::project::amf::read(input, name)?;
        Ok((Self::Amf(objects, None), use_inches))
    }

    pub fn drc(input: &[u8], name: &str) -> Result<Self, SliceError> {
        let volume = crate::project::drc::read(input, name).map_err(SliceError::model_read)?;
        Ok(Self::Drc(Box::new(volume), None))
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
                crate::project::load::read_cli_geometry(input, name, first, selection)?;
                return Err(SliceError::FileListInvalidOrder);
            }
            let (mut project, _) =
                crate::project::load_project_for_profiles(input).map_err(SliceError::model_read)?;
            if let Some(plate) = selection.filter(|&plate| plate > 0) {
                project.prepare_import_scope(Some(plate));
            }
            return Ok(Self::Saved(Box::new(project)));
        }
        let mut model = crate::project::load::read_cli_geometry(input, name, first, selection)?;
        for object in &mut model.objects {
            object.source_model_path = name.to_owned();
        }
        Ok(Self::Plain(Box::new(model), None))
    }

    pub fn with_cli_filament_slot(self, slot: Option<i32>) -> Self {
        let slot = slot.filter(|&id| id > 0).map(OrcaInt);
        match self {
            Self::Stl(model) => {
                Self::Stl(Box::new(model.with_cli_filament_slot(slot.map(|s| s.0))))
            }
            Self::Obj(volume, _) => Self::Obj(volume, slot),
            Self::Amf(objects, _) => Self::Amf(objects, slot),
            Self::Drc(volume, _) => Self::Drc(volume, slot),
            Self::Plain(project, _) => Self::Plain(project, slot),
            Self::Saved(project) => Self::Saved(project),
        }
    }

    fn cli_filament_slot(&self) -> Option<i32> {
        match self {
            Self::Stl(stl) => stl.cli_filament_slot.map(|slot| slot.0),
            Self::Obj(_, slot) | Self::Amf(_, slot) | Self::Drc(_, slot) | Self::Plain(_, slot) => {
                slot.map(|slot| slot.0)
            }
            Self::Saved(_) => None,
        }
    }

    pub(super) fn append(self, objects: &mut Vec<ProjectObject>) {
        match self {
            Self::Stl(model) => append_stl(*model, objects),
            Self::Amf(mut model, slot) => {
                set_cli_filament_slot(&mut model, slot);
                for object in &mut model {
                    object.ensure_on_bed();
                }
                objects.extend(model);
            }
            Self::Plain(project, slot) => {
                let mut model = project.objects;
                set_cli_filament_slot(&mut model, slot);
                objects.extend(model);
            }
            Self::Saved(_) => unreachable!("saved project must be first"),
            Self::Obj(volume, slot) | Self::Drc(volume, slot) => {
                let transform = volume.on_bed_transform();
                let mut object = mesh_object(*volume, transform, true, true);
                object.region_overrides.extruder = slot;
                objects.push(object);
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

pub(super) fn cli_used_filaments(models: &[CliModel]) -> std::collections::BTreeSet<i32> {
    models
        .iter()
        .filter_map(CliModel::cli_filament_slot)
        .filter(|&id| id > 0)
        .collect()
}

/// The settings of the last 3MF's plates, empty when it has none. Every 3MF read replaces
/// `plate_data_src` (`OrcaSlicer.cpp:1757`), whose plates `PartPlateList::load_from_3mf_structure`
/// then loads (`PartPlate.cpp:8548-8553`).
pub(super) fn last_plain_plates(models: &[CliModel]) -> Option<Vec<PlateSettings>> {
    models.iter().rev().find_map(|model| match model {
        CliModel::Plain(project, _) => {
            let mut plates = project.documents.model_settings.plates.clone();
            for plate in &mut plates {
                plate.model_instances.clear();
            }
            Some(plates)
        }
        _ => None,
    })
}

fn set_cli_filament_slot(objects: &mut [ProjectObject], slot: Option<OrcaInt>) {
    let Some(slot) = slot else {
        return;
    };
    for object in objects {
        object.region_overrides.extruder = Some(slot);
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
        let cli_used_filaments = cli_used_filaments(&models);
        let plate_settings = last_plain_plates(&models).unwrap_or_default();
        // OrcaSlicer.cpp:1742-1750: a plain 3MF in the first position supplies its embedded config.
        let first_raw = match models.first() {
            Some(CliModel::Plain(project, _))
                if !project.documents.project_settings_raw.is_empty() =>
            {
                Some(project.documents.project_settings_raw.clone())
            }
            _ => None,
        };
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
                CliModel::Plain(..) => {
                    first_archive.get_or_insert(index as u32);
                }
                CliModel::Obj(..) | CliModel::Amf(..) | CliModel::Drc(..) => {}
                CliModel::Saved(_) => unreachable!("saved project must be first"),
            }
            model.append(&mut objects);
        }
        // OrcaSlicer.cpp:1940–1967,4039–4056 clones within each input first.
        // Single inputs allocate every object and volume before default instances
        // (`Model::add_default_instances`, `Model.cpp:331`).
        let single = count == 1;
        let mut labels = if single {
            let mut labels = ObjectIdCounter::model_read();
            objects
                .iter()
                .for_each(|object| labels.add_object_volumes(object.volumes.len()));
            labels
        } else {
            ObjectIdCounter::cli_merge(count, objects.iter().map(Into::into), clones, first_archive)
        };
        let mut instances = Vec::with_capacity(objects.len());
        let mut volume_id = 0;
        for (index, object) in objects.iter_mut().enumerate() {
            object.id = index as u32 + 1;
            if !single {
                labels.add_object_volumes(object.volumes.len());
            }
            for volume in &mut object.volumes {
                volume.id = volume_id;
                volume.mesh_preparation.key = volume_id as i32;
                volume_id += 1;
            }
            for (i, instance) in object.instances.iter_mut().enumerate() {
                let first = single && index == 0 && i == 0;
                let label = labels.instance_label(instance, first);
                let identity = [object.id, i as u32, label];
                *instance = ProjectInstance::new(
                    identity,
                    instance.printable,
                    instance.auto_drop,
                    instance.transform,
                );
                instances.push(identity);
            }
            if !single || index > 0 {
                labels.add_layer_height_profile();
            }
            object.import_instances.clone_from(&object.instances);
        }
        let name = objects[0].source_model_path.clone();
        let mut project = Self::from_stl_objects(&name, objects);
        project.initialize_plate(instances);
        for id in 2..=plate_settings.len() as u32 {
            project.plates.push(PlateMetadata::new(id, Vec::new()));
        }
        project.cli_used_filaments = cli_used_filaments;
        project.cli_plate_data_src_present = !plate_settings.is_empty();
        project.documents.model_settings.plates = plate_settings;
        if let Some(raw) = first_raw {
            project.documents.project_settings_raw = raw;
        }
        project
    }
}
