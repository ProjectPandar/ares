use super::{Project, ProjectObject, ProjectVolume};
use crate::{AmfLoadError, OrcaInt, SliceError, project::domain::ImportedStl};

mod load;
mod merge;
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
    Amf {
        objects: Vec<ProjectObject>,
        extra_ids: u32,
        slot: Option<OrcaInt>,
        use_inches: bool,
    },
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
            Self::Amf {
                objects: loaded.objects,
                extra_ids: loaded.import_extra_ids,
                slot: None,
                use_inches: loaded.use_inches,
            },
            loaded.use_inches,
        ))
    }

    pub fn drc(input: &[u8], name: &str) -> Result<Self, SliceError> {
        let volume = crate::project::drc::read(input, name).map_err(SliceError::model_read)?;
        Ok(Self::Drc(Box::new(volume), None))
    }

    /// The first 3MF already open: Bambu-family projects keep their saved
    /// transforms; every other project is grounded and gets plain provenance
    /// (`OrcaSlicer.cpp:2005-2017`).
    pub fn first_open_project(mut project: Project, name: &str) -> Self {
        if !project.documents().bbl_family_3mf {
            project.ensure_import_objects_on_bed();
            objects::seed_plain_source_provenance(&mut project, name);
        }
        Self::Saved(Box::new(project))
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
            return Ok(Self::first_open_project(project, name));
        }
        if first {
            let (mut project, _) = crate::project::load_project_for_profiles(input, name)
                .map_err(SliceError::model_read)?;
            if project.has_plate_records
                && let Some(plate) = selection.filter(|&plate| plate > 0)
            {
                project.prepare_import_scope(Some(plate));
            }
            return Ok(Self::first_open_project(project, name));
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
            Self::Amf {
                objects,
                extra_ids,
                use_inches,
                ..
            } => Self::Amf {
                objects,
                extra_ids,
                slot,
                use_inches,
            },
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
            | Self::Amf { slot, .. }
            | Self::Drc(_, slot)
            | Self::Plain(_, slot)
            | Self::Prepared(Prepared { slot, .. }) => slot.map(|slot| slot.0),
            Self::Saved(_) => None,
        }
    }

    /// Plate records of a 3MF input; no other fresh model has any.
    pub(super) fn plain_plates(&self) -> Option<super::cli_saved::LastThreeMfPlates> {
        match self {
            Self::Plain(project, _) | Self::Saved(project) => Some(last_three_mf_plates(project)),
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
            Self::Amf { extra_ids, .. }
            | Self::Prepared(Prepared {
                import_extra_ids: extra_ids,
                ..
            }) => *extra_ids,
            _ => 0,
        }
    }
}

fn last_three_mf_plates(project: &Project) -> super::cli_saved::LastThreeMfPlates {
    super::cli_saved::LastThreeMfPlates {
        has_records: project.has_plate_records,
        plate_ids: project
            .plates
            .iter()
            .map(super::PlateMetadata::id)
            .collect(),
        settings: project.documents.model_settings.plates.clone(),
        slice_plates: project.documents.slice_plates.clone(),
    }
}

pub(super) fn cli_used_filaments(models: &[CliModel]) -> std::collections::BTreeSet<i32> {
    models
        .iter()
        .filter_map(CliModel::cli_filament_slot)
        .filter(|&id| id > 0)
        .collect()
}
