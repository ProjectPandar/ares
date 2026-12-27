//! Model volume copying and fixed plate construction (`OrcaSlicer.cpp:732-760,823-1097,4911-4936`).
mod assemble;
mod list;
mod model;
use model::model;

use std::collections::HashMap;

use super::{
    PlateMetadata, Project, ProjectInstance, ProjectObject, ProjectVolume, Transform3d,
    multipart::stl_volume,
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

    /// Number of manifest or assembled plates (`OrcaSlicer.cpp:6426,6510-6515`).
    pub fn plate_count(&self) -> usize {
        match &self.source {
            AssemblySource::Model(project) | AssemblySource::List(project, _) => {
                project.plates().len().max(1)
            }
            AssemblySource::Archive(_) => 1,
        }
    }

    /// Formats `Model::print_info` text for a non-archive assembly (`OrcaSlicer.cpp:6335-6340`).
    pub fn print_info(&self) -> Result<String, crate::SliceError> {
        match &self.source {
            AssemblySource::Model(project) | AssemblySource::List(project, _) => {
                project.print_info_text()
            }
            AssemblySource::Archive(_) => Err(crate::SliceError::InvalidInput(
                "archive assembly info is handled by the 3MF loader".into(),
            )),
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
        let object = object(
            1,
            String::new(),
            "Assembly".to_owned(),
            volumes,
            Default::default(),
        );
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
        let mut plate_ranges = Vec::new();
        let mut names = Vec::new();
        let mut volume_id = 0;
        let mut object_ids = super::object_id::ObjectIdCounter::assemble_list();
        let mut obj_colours = Vec::new();
        let mut filament_counts = Vec::new();
        let mut rng = obj::colour::Rng::new();
        let mut temp_index = 0usize;
        for (plate_index, plate) in list.plates.iter().enumerate() {
            let assembly_settings = plate.decode_plate_params()?;
            let start = objects.len();
            let targets = list::AppendTargets {
                objects: &mut objects,
                volume_id: &mut volume_id,
                object_ids: &mut object_ids,
                all_colours: &mut obj_colours,
                rng: &mut rng,
                temp_index: &mut temp_index,
            };
            let filament_count =
                list::append_plate_objects(targets, &files, plate, plate_index, resolver)?;
            filament_counts.push(filament_count);
            plate_ranges.push((start, objects.len(), assembly_settings));
            names.push(plate.plate_name.clone());
        }
        // OrcaSlicer.cpp:2034 allocates default instances after construct_assemble_list returns.
        for object in &mut objects {
            let label = object_ids.add_instance();
            let instance =
                ProjectInstance::new([object.id(), 0, label], true, true, Transform3d::IDENTITY);
            object.instances[0] = instance.clone();
            object.import_instances[0] = instance;
        }
        let plate_models = plate_ranges
            .into_iter()
            .enumerate()
            .map(|(plate_index, (start, end, assembly_settings))| {
                let instances = objects[start..end]
                    .iter()
                    .map(|object| [object.id(), 0, object.instances()[0].labeled_id()])
                    .collect();
                let mut metadata = PlateMetadata::new(plate_index as u32 + 1, instances);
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

pub(super) fn set_volume_extruder(volume: &mut ProjectVolume, filament: i32) {
    volume.region_overrides.extruder = Some(OrcaInt(filament));
}

fn object(
    id: u32,
    source: String,
    name: String,
    volumes: Vec<ProjectVolume>,
    (overrides, region): (ObjectOptionOverrides, RegionOptionOverrides),
) -> ProjectObject {
    ProjectObject::new(
        source,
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
