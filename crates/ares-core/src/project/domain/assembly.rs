//! Model volume copying and fixed plate construction (`OrcaSlicer.cpp:732-760,823-1097,4911-4936`).
mod list;

use std::collections::HashMap;

use super::{
    PlateMetadata, Point3d, Project, ProjectDocuments, ProjectInstance, ProjectModel,
    ProjectObject, ProjectVolume, Transform3d, multipart::stl_volume, plate_selection,
};
use crate::{
    MtlLookup, OrcaInt, SliceError,
    options::{ObjectOptionOverrides, RegionOptionOverrides},
    project::obj,
};

pub use list::AssemblyList;
pub(crate) use list::AssemblyListPlacement;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AssemblyArrangeOptions {
    pub(crate) allow_rotations: bool,
    pub(crate) align_to_y_axis: Option<bool>,
    pub(crate) allow_multicolor_oneplate: Option<bool>,
    pub(crate) avoid_extrusion_cali_region: bool,
}

#[derive(Debug)]
pub enum AssemblyError {
    Invalid(String),
    Missing(String),
    Config(String),
    Data(String),
}

impl AssemblyError {
    pub fn return_code(&self) -> i32 {
        match self {
            Self::Invalid(_) => -2,
            Self::Missing(_) => -3,
            Self::Config(_) => -5,
            Self::Data(_) => -6,
        }
    }

    pub fn error_string(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "Invalid parameters to the slicer.",
            Self::Missing(_) => "The input files to the slicer are not found.",
            Self::Config(_) => "The input preset file is invalid and can not be parsed.",
            Self::Data(_) => "The input model file to the slicer can not be parsed.",
        }
    }
}

impl std::fmt::Display for AssemblyError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::Invalid(message)
            | Self::Missing(message)
            | Self::Config(message)
            | Self::Data(message) => message,
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for AssemblyError {}

#[derive(Clone, Copy, Debug)]
pub struct AssemblyFile<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
}

/// An assembly ready for profile application and plate slicing.
#[derive(Debug)]
pub struct Assembly<'a> {
    pub(crate) source: AssemblySource<'a>,
    pub(crate) arrange_options: AssemblyArrangeOptions,
    pub(crate) obj_colours: Vec<[f32; 4]>,
}

#[derive(Debug)]
pub(crate) enum AssemblySource<'a> {
    Model(Box<Project>),
    List(Box<Project>, AssemblyListPlacement),
    Archive(AssemblyFile<'a>),
}

impl Assembly<'_> {
    /// OBJ cluster colours appended across this assembly's coloured inputs.
    pub fn obj_colours(&self) -> &[[f32; 4]] {
        &self.obj_colours
    }

    pub fn archive(&self) -> Option<AssemblyFile<'_>> {
        match self.source {
            AssemblySource::Archive(file) => Some(file),
            AssemblySource::Model(_) | AssemblySource::List(..) => None,
        }
    }

    /// Sets the CLI packing options for arranged assembly inputs.
    #[must_use]
    pub fn with_arrange_options(
        mut self,
        allow_rotations: bool,
        align_to_y_axis: Option<bool>,
        allow_multicolor_oneplate: Option<bool>,
        avoid_extrusion_cali_region: bool,
    ) -> Self {
        self.arrange_options = AssemblyArrangeOptions {
            allow_rotations,
            align_to_y_axis,
            allow_multicolor_oneplate,
            avoid_extrusion_cali_region,
        };

        self
    }
}

fn has_suffix(path: &str, suffix: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case(suffix))
}

impl<'a> Assembly<'a> {
    pub fn from_models(
        files: &[AssemblyFile<'a>],
        filament_ids: &[i32],
    ) -> Result<Self, AssemblyError> {
        Self::from_models_with_mtl(files, filament_ids, |_, _| MtlLookup::Missing)
    }

    pub fn from_models_with_mtl(
        files: &[AssemblyFile<'a>],
        filament_ids: &[i32],
        resolve_mtl: impl Fn(&str, &str) -> MtlLookup,
    ) -> Result<Self, AssemblyError> {
        if files.is_empty() {
            return Err(AssemblyError::Invalid(
                "Invalid params: --assemble needs at least one input model.".into(),
            ));
        }
        if !filament_ids.is_empty() && filament_ids.len() != files.len() {
            return Err(AssemblyError::Invalid(format!(
                "loaded_filament_ids size {} should be the same with input files size {}",
                filament_ids.len(),
                files.len()
            )));
        }
        if let [file] = files
            && has_suffix(file.path, "3mf")
        {
            if !filament_ids.is_empty() {
                return Err(AssemblyError::Invalid(
                    "can not load 3mf when set loaded_filament_ids or clone_objects".into(),
                ));
            }
            return Ok(Self {
                source: AssemblySource::Archive(*file),
                arrange_options: AssemblyArrangeOptions::default(),
                obj_colours: Vec::new(),
            });
        }
        let volumes = files
            .iter()
            .enumerate()
            .map(|(index, file)| {
                let mut volume = if has_suffix(file.path, "stl") {
                    read_stl(*file, basename(file.path), index as u32)?
                } else if has_suffix(file.path, "obj") {
                    let file_resolver = |_: &str, name: &str| resolve_mtl(file.path, name);
                    obj::load(file.bytes, basename(file.path), &file_resolver)
                        .map_err(|error| AssemblyError::Data(format!("{}: {error}", file.path)))?
                        .volume
                } else {
                    return Err(AssemblyError::Invalid(
                        "positional assembly requires STL, OBJ or one 3MF input".into(),
                    ));
                };
                set_volume_extruder(
                    &mut volume,
                    filament_ids.get(index).copied().unwrap_or(0).max(0),
                );
                Ok(volume)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let object = object(1, "Assembly".to_owned(), volumes, Default::default());
        let mut project = model(
            vec![object],
            vec![PlateMetadata::new(1, vec![identity(1)])],
            Vec::new(),
        );
        project
            .cli_used_filaments
            .extend(filament_ids.iter().copied().filter(|&id| id > 0));
        Ok(Self {
            source: AssemblySource::Model(Box::new(project)),
            arrange_options: AssemblyArrangeOptions::default(),
            obj_colours: Vec::new(),
        })
    }

    pub fn from_list(
        list: &AssemblyList,
        files: &[AssemblyFile<'_>],
    ) -> Result<Self, AssemblyError> {
        Self::from_list_with_mtl(list, files, |_, _| MtlLookup::Missing)
    }

    pub fn from_list_with_mtl(
        list: &AssemblyList,
        files: &[AssemblyFile<'_>],
        resolve_mtl: impl Fn(&str, &str) -> MtlLookup,
    ) -> Result<Self, AssemblyError> {
        let resolver: &dyn Fn(&str, &str) -> MtlLookup = &resolve_mtl;
        let files = files
            .iter()
            .map(|file| (file.path, *file))
            .collect::<HashMap<_, _>>();
        let mut objects: Vec<ProjectObject> = Vec::new();
        let mut plate_models = Vec::new();
        let mut names = Vec::new();
        let mut volume_id = 0;
        let mut obj_colours = Vec::new();
        let mut filament_counts = Vec::new();
        let mut rng = obj::colour::Rng::new();
        for (plate_index, plate) in list.plates.iter().enumerate() {
            let assembly_settings = plate.decode_plate_params()?;
            let start = objects.len();
            let targets = list::AppendTargets {
                objects: &mut objects,
                volume_id: &mut volume_id,
                all_colours: &mut obj_colours,
                rng: &mut rng,
            };
            let filament_count =
                list::append_plate_objects(targets, &files, plate, plate_index, resolver)?;
            filament_counts.push(filament_count);
            let instances = objects[start..]
                .iter()
                .map(|object| identity(object.id()))
                .collect();
            let mut metadata = PlateMetadata::new(plate_index as u32 + 1, instances);
            metadata.assembly_settings = assembly_settings;
            plate_models.push(metadata);
            names.push(plate.plate_name.clone());
        }
        let model = Box::new(model(objects, plate_models, names));
        Ok(Self {
            source: AssemblySource::List(
                model,
                AssemblyListPlacement {
                    filament_counts,
                    arranged: list.arranged_plate_indexes(),
                },
            ),
            arrange_options: AssemblyArrangeOptions::default(),
            obj_colours,
        })
    }
}

fn basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap()
}

fn read_stl(file: AssemblyFile<'_>, name: &str, id: u32) -> Result<ProjectVolume, AssemblyError> {
    stl_volume(file.bytes, name, id)
        .map(|(volume, _)| volume)
        .map_err(|error| AssemblyError::Data(format!("{}: {error}", file.path)))
}

fn set_volume_extruder(volume: &mut ProjectVolume, filament: i32) {
    volume.region_overrides.extruder = Some(OrcaInt(filament));
}

fn object(
    id: u32,
    name: String,
    volumes: Vec<ProjectVolume>,
    (overrides, region): (ObjectOptionOverrides, RegionOptionOverrides),
) -> ProjectObject {
    ProjectObject::new(
        name.clone(),
        id,
        (name, String::new(), overrides, region),
        volumes,
        vec![ProjectInstance::new(
            identity(id),
            true,
            true,
            Transform3d::IDENTITY,
        )],
    )
}

fn identity(id: u32) -> [u32; 3] {
    [id, 0, id]
}

fn model(objects: Vec<ProjectObject>, plates: Vec<PlateMetadata>, names: Vec<String>) -> Project {
    use crate::project::{
        filament_sequence::FilamentSequences,
        model_settings::{Metadata, ModelSettings, PlateSettings},
        slice_info::{SliceInfo, SliceInfoHeader},
    };
    Project::new(
        vec![ProjectModel::new(
            String::new(),
            objects.iter().map(ProjectObject::id).collect(),
        )],
        objects,
        plates,
        Default::default(),
        ProjectDocuments {
            model_settings: ModelSettings {
                objects: Vec::new(),
                plates: names
                    .into_iter()
                    .map(|value| PlateSettings {
                        metadata: vec![Metadata {
                            key: "plater_name".into(),
                            value,
                        }],
                        model_instances: Vec::new(),
                    })
                    .collect(),
                assemble: None,
            },
            project_settings_raw: Default::default(),
            embedded_post_process_nonempty: false,
            embedded_process_compatible: true,
            config_substitutions: Vec::new(),
            slice_info: SliceInfo {
                header: SliceInfoHeader { items: Vec::new() },
            },
            filament_sequences: FilamentSequences(Default::default()),
            plate_documents: Vec::new(),
            has_painted_layer_height_profile: false,
            bbl_family_3mf: false,
            cli_bbl_3mf: false,
            preset_file_version: None,
            model_metadata: Default::default(),
            preset_selection: None,
            config_composer: crate::project::domain::ConfigComposer::CliRun,
            project_presets: Vec::new(),
        },
    )
}

impl Project {
    pub(crate) fn assemble_loaded_archive(&mut self) -> Result<(), SliceError> {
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
        self.objects
            .push(object(1, "Assembly".into(), volumes, Default::default()));
        self.models = vec![ProjectModel::new(String::new(), vec![1])];
        self.initialize_plate(vec![identity(1)]);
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
