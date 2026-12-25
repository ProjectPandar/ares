//! Model volume copying and fixed plate construction (`OrcaSlicer.cpp:732-760,823-1097,4911-4936`).
mod list;
mod project;

use std::collections::HashMap;

use super::{
    PlateMetadata, Project, ProjectDocuments, ProjectInstance, ProjectModel, ProjectObject,
    ProjectVolume, Transform3d, multipart::stl_volume, object_id::ObjectIdCounter,
};
use crate::{
    MtlLookup, OrcaInt,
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
    pub(crate) plate: Option<u32>,
    pub(crate) repetitions: i32,
    pub(crate) arrange: bool,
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

    /// Assembles the objects of `plate` only and prints the result `repetitions` times on it.
    #[must_use]
    pub fn with_selected_plate(
        mut self,
        plate: Option<u32>,
        repetitions: i32,
        arrange: bool,
    ) -> Self {
        self.plate = plate;
        self.repetitions = repetitions;
        self.arrange = arrange;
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
                plate: None,
                repetitions: 1,
                arrange: false,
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
        let label = ObjectIdCounter::assembled_meshes(files.len() as u32).assembled_instance();
        let identity = [1, 0, label];
        let object = object(identity, "Assembly".to_owned(), volumes, Default::default());
        let mut project = model(
            vec![object],
            vec![PlateMetadata::new(1, vec![identity])],
            Vec::new(),
        );
        project
            .cli_used_filaments
            .extend(filament_ids.iter().copied().filter(|&id| id > 0));
        Ok(Self {
            source: AssemblySource::Model(Box::new(project)),
            arrange_options: AssemblyArrangeOptions::default(),
            plate: None,
            repetitions: 1,
            arrange: false,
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
        // The outer model and `temp_model` (`OrcaSlicer.cpp:828,2013`).
        let mut labels = ObjectIdCounter::model_read();
        let mut plates = Vec::new();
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
                labels: &mut labels,
            };
            let filament_count =
                list::append_plate_objects(targets, &files, plate, plate_index, resolver)?;
            filament_counts.push(filament_count);
            plates.push((start..objects.len(), assembly_settings));
            names.push(plate.plate_name.clone());
        }
        // `add_default_instances` follows the last object (`OrcaSlicer.cpp:2038`).
        for object in &mut objects {
            let identity = [object.id, 0, labels.add_instance()];
            object.instances = vec![object.instances[0].copy_with_identity(identity)];
            object.import_instances.clone_from(&object.instances);
        }
        let plate_models = (1..)
            .zip(plates)
            .map(|(id, (range, assembly_settings))| {
                let instances = objects[range]
                    .iter()
                    .map(|object| [object.id, 0, object.instances[0].labeled_id()])
                    .collect();
                let mut metadata = PlateMetadata::new(id, instances);
                metadata.assembly_settings = assembly_settings;
                metadata
            })
            .collect();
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
            plate: None,
            repetitions: 1,
            arrange: false,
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
    identity: [u32; 3],
    name: String,
    volumes: Vec<ProjectVolume>,
    (overrides, region): (ObjectOptionOverrides, RegionOptionOverrides),
) -> ProjectObject {
    ProjectObject::new(
        name.clone(),
        identity[0],
        (name, String::new(), overrides, region),
        volumes,
        vec![ProjectInstance::new(
            identity,
            true,
            true,
            Transform3d::IDENTITY,
        )],
    )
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
            preset_file_version: None,
            model_metadata: Default::default(),
            preset_selection: None,
            config_composer: crate::project::domain::ConfigComposer::CliRun,
        },
    )
}
