use super::{Project, ProjectInstance, ProjectObject, ProjectVolume};
use crate::{
    AmfLoadError, OrcaInt, SliceError,
    project::domain::{ImportedStl, object_id::ObjectIdCounter},
};

mod load;
mod objects;
pub use load::CliModelLoad;

#[derive(Clone)]
pub struct Prepared {
    pub(in crate::project::domain) objects: Vec<ProjectObject>,
    clones: u32,
    import_extra_ids: u32,
    slot: Option<OrcaInt>,
    /// Plate records of the plain 3MF these objects come from.
    plates: Option<super::cli_saved::LastThreeMfPlates>,
    load_warnings: Vec<String>,
}

/// One model read before plate selection (OrcaSlicer.cpp:1724–1768,6441–6446).
#[derive(Clone)]
pub enum CliModel {
    Stl(Box<ImportedStl>),
    Obj(Box<ProjectVolume>, Option<OrcaInt>),
    Amf(Vec<ProjectObject>, u32, Option<OrcaInt>),
    Drc(Box<ProjectVolume>, Option<OrcaInt>),
    Plain(Box<Project>, Option<OrcaInt>),
    Saved(Box<Project>),
    /// A fresh model other than STL after `--clone-objects`.
    Prepared(Prepared),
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
        let mut loaded = crate::project::amf::read(input, name)?;
        let mut key = 0i32;
        for object in &mut loaded.objects {
            for volume in &mut object.volumes {
                volume.mesh_preparation.key = key;
                key += 1;
            }
        }
        Ok((
            Self::Amf(loaded.objects, loaded.import_extra_ids, None),
            loaded.use_inches,
        ))
    }

    pub fn drc(input: &[u8], name: &str) -> Result<Self, SliceError> {
        let volume = crate::project::drc::read(input, name).map_err(SliceError::model_read)?;
        Ok(Self::Drc(Box::new(volume), None))
    }

    /// A plain 3MF that is already open, as `plain_3mf_selected` leaves it.
    pub fn plain_from_project(mut project: Project, name: &str) -> Self {
        project.ensure_import_objects_on_bed();
        for object in &mut project.objects {
            object.source_model_path = name.to_owned();
        }
        Self::Plain(Box::new(project), None)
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
            let (mut project, _) = crate::project::load_project_for_profiles(input, name)
                .map_err(SliceError::model_read)?;
            if project.has_plate_records
                && let Some(plate) = selection.filter(|&plate| plate > 0)
            {
                project.prepare_import_scope(Some(plate));
            }
            return Ok(Self::Saved(Box::new(project)));
        }
        if first {
            let (mut project, _) = crate::project::load_project_for_profiles(input, name)
                .map_err(SliceError::model_read)?;
            project.ensure_import_objects_on_bed();
            objects::seed_plain_source_provenance(&mut project, name);
            if project.has_plate_records
                && let Some(plate) = selection.filter(|&plate| plate > 0)
            {
                project.prepare_import_scope(Some(plate));
            }
            return Ok(Self::Saved(Box::new(project)));
        }
        let mut model = crate::project::load::read_cli_geometry(input, name, false, selection)?;
        for object in &mut model.objects {
            object.source_model_path = name.to_owned();
        }
        objects::seed_plain_source_provenance(&mut model, name);
        Ok(Self::Plain(Box::new(model), None))
    }

    pub fn substitutions(&self) -> &[crate::ConfigSubstitution] {
        match self {
            Self::Plain(project, _) | Self::Saved(project) => project.config_substitutions(),
            _ => &[],
        }
    }

    pub fn with_cli_filament_slot(self, slot: Option<i32>) -> Self {
        let slot = slot.filter(|&id| id > 0).map(OrcaInt);
        match self {
            Self::Stl(model) => {
                Self::Stl(Box::new(model.with_cli_filament_slot(slot.map(|s| s.0))))
            }
            Self::Obj(volume, _) => Self::Obj(volume, slot),
            Self::Amf(objects, extra_ids, _) => Self::Amf(objects, extra_ids, slot),
            Self::Drc(volume, _) => Self::Drc(volume, slot),
            Self::Plain(project, _) => Self::Plain(project, slot),
            Self::Prepared(prepared) => Self::Prepared(Prepared { slot, ..prepared }),
            Self::Saved(project) => Self::Saved(project),
        }
    }

    fn repair_id_offset(&self) -> u32 {
        match self {
            Self::Stl(stl) => stl.cli_repair_id_offset(),
            _ => 0,
        }
    }

    fn cli_filament_slot(&self) -> Option<i32> {
        match self {
            Self::Stl(stl) => stl.cli_filament_slot.map(|slot| slot.0),
            Self::Obj(_, slot)
            | Self::Amf(_, _, slot)
            | Self::Drc(_, slot)
            | Self::Plain(_, slot)
            | Self::Prepared(Prepared { slot, .. }) => slot.map(|slot| slot.0),
            Self::Saved(_) => None,
        }
    }

    /// Plate records of a plain 3MF; no other fresh model has any.
    pub(super) fn plain_plates(&self) -> Option<super::cli_saved::LastThreeMfPlates> {
        match self {
            Self::Plain(project, _) => Some(super::cli_saved::LastThreeMfPlates {
                has_records: project.has_plate_records,
                plate_ids: project
                    .plates
                    .iter()
                    .map(super::PlateMetadata::id)
                    .collect(),
                settings: project.documents.model_settings.plates.clone(),
            }),
            Self::Prepared(prepared) => prepared.plates.clone(),
            _ => None,
        }
    }

    pub(in crate::project) fn split_allocations(&self) -> u32 {
        match self {
            Self::Plain(project, _) => project
                .objects
                .iter()
                .filter_map(|object| object.split_allocation)
                .sum(),
            _ => 0,
        }
    }

    /// Extra `ObjectID`s allocated during AMF import beyond object/volume/instance counts.
    pub(super) fn import_extra_ids(&self) -> u32 {
        match self {
            Self::Amf(_, extra_ids, _)
            | Self::Prepared(Prepared {
                import_extra_ids: extra_ids,
                ..
            }) => *extra_ids,
            _ => 0,
        }
    }
}

fn sharing_key(
    volume: &ProjectVolume,
    sharing: &mut std::collections::HashMap<usize, i32>,
    next: &mut i32,
) -> i32 {
    let identity = volume.mesh().geometry_identity();
    if let Some(&key) = sharing.get(&identity) {
        return key;
    }
    let key = *next;
    *next += 1;
    sharing.insert(identity, key);
    key
}

pub(super) fn cli_used_filaments(models: &[CliModel]) -> std::collections::BTreeSet<i32> {
    models
        .iter()
        .filter_map(CliModel::cli_filament_slot)
        .filter(|&id| id > 0)
        .collect()
}

impl Project {
    pub(crate) fn from_cli_stl_models(models: Vec<ImportedStl>) -> Self {
        Self::from_cli_models(models.into_iter().map(Into::into).collect())
    }

    pub(crate) fn from_cli_models(models: Vec<CliModel>) -> Self {
        Self::from_cli_models_with_splits(models, 0)
    }

    pub(crate) fn from_cli_models_with_splits(
        mut models: Vec<CliModel>,
        split_allocations: u32,
    ) -> Self {
        let load_warnings = models
            .iter()
            .flat_map(|model| model.load_warnings().iter().cloned())
            .collect::<Vec<_>>();
        if matches!(models.first(), Some(CliModel::Saved(_))) {
            let CliModel::Saved(project) = models.remove(0) else {
                unreachable!();
            };
            let mut project = Self::merge_saved_project(*project, models);
            project.documents.load_warnings.extend(load_warnings);
            return project;
        }
        let cli_used_filaments = cli_used_filaments(&models);
        let last_plates = super::cli_saved::last_plain_plates(&models);
        let saved_plate_count = last_plates.as_ref().map_or(0, |last| {
            if last.has_records {
                last.plate_ids.len() as u32
            } else {
                0
            }
        });
        // `OrcaSlicer.cpp:1742-1758,1995-1996`: a plain/foreign 3MF in position 0
        // loads its `Metadata/project_settings.config` into `m_print_config`.
        let first_plain_docs = match models.first() {
            Some(CliModel::Plain(first, _)) if !first.documents.project_settings_raw.is_empty() => {
                Some(first.documents.clone_shallow())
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
        let single_amf = count == 1 && matches!(models.first(), Some(CliModel::Amf(..)));
        let mut objects = Vec::with_capacity(models.len());
        let mut first_archive = None;
        let mut clones = 0;
        let mut import_extra_ids = 0u32;
        let mut repair_id_offset = 0u32;
        for (index, model) in models.into_iter().enumerate() {
            clones += model.cli_clones();
            import_extra_ids += model.import_extra_ids();
            repair_id_offset = repair_id_offset.saturating_add(model.repair_id_offset());
            if model.plain_plates().is_some() {
                first_archive.get_or_insert(index as u32);
            }
            let start = objects.len();
            let is_amf = matches!(model, CliModel::Amf(..));
            model.append(&mut objects);
            // OrcaSlicer.cpp:4045 merges `m_models` via `Model::add_object(*o)`
            // (`Model.cpp:654`), which sets default `extruder = 1` on merged objects.
            if count > 1 && is_amf {
                objects::seed_merged_amf_extruder(&mut objects[start..]);
            }
        }
        // OrcaSlicer.cpp:1940–1967,4039–4056 clones within each input first.
        // Single inputs allocate every object and volume before default instances
        // (`Model::add_default_instances`, `Model.cpp:331`), and their clones after them.
        let single = count == 1 && clones == 0;
        let mut labels = if count == 1 {
            let mut labels = ObjectIdCounter::model_read();
            labels.add_import_skips(import_extra_ids);
            objects[..if single { objects.len() } else { 1 }]
                .iter()
                .for_each(|object| labels.add_object_volumes(object.volumes.len()));
            labels
        } else {
            let mut labels = ObjectIdCounter::cli_merge(count, &objects, clones, first_archive);
            labels.add_import_skips(split_allocations + import_extra_ids);
            labels
        };
        let mut instances = Vec::with_capacity(objects.len());
        let mut volume_id = 0;
        let mut next_sharing_key = 0_i32;
        let mut sharing = std::collections::HashMap::new();
        for (index, object) in objects.iter_mut().enumerate() {
            object.id = index as u32 + 1;
            let read_first = count == 1 && index == 0;
            if !single && !read_first {
                labels.add_object_volumes(object.volumes.len());
            }
            for volume in &mut object.volumes {
                volume.id = volume_id;
                let key = sharing_key(volume, &mut sharing, &mut next_sharing_key);
                volume.mesh_preparation.key = key;
                volume_id += 1;
            }
            for (i, instance) in object.instances.iter_mut().enumerate() {
                let first = read_first && i == 0;
                let label = labels.instance_label(instance, single && single_amf, first);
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
        let name = objects
            .first()
            .map(|object| object.source_model_path.clone())
            .unwrap_or_default();
        let mut project = Self::from_stl_objects(&name, objects);
        project.cli_repair_id_offset = repair_id_offset;
        if let Some(mut documents) = first_plain_docs {
            documents.load_warnings = load_warnings;
            project.documents = documents;
        } else {
            project.documents.load_warnings = load_warnings;
        }
        if let Some(last) = last_plates {
            super::cli_saved::apply_last_plates(&mut project, last, instances);
        } else {
            project.initialize_plate(instances);
        }
        project.cli_saved_plate_count = saved_plate_count;
        project.cli_used_filaments = cli_used_filaments;
        project.cli_loaded_object_id = if count == 1 {
            ObjectIdCounter::cli_loaded(1, project.objects(), clones, first_archive)
        } else {
            labels.finish_merged_loaded(count, first_archive);
            labels.value()
        };
        project
    }
}
