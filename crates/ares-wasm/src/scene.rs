//! Scene data for the browser plater (`GLCanvas3D` volumes / `3DBed`):
//! project or STL meshes as flat buffers plus JSON metadata.

use std::collections::BTreeMap;

use ares_core::{
    FilamentOptions, Model, ModelFileInfo, PrinterOptions, ProcessOptions, Project,
    ProjectInstance, ProjectObject, ProjectRuntimeOptions, ProjectVolumeType, SliceError,
    Transform3d,
};
mod model_file;
pub use model_file::scene_from_bytes_named;
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct SceneMetadata<'a> {
    format: &'static str,
    objects: Vec<SceneObject<'a>>,
    plates: Vec<ScenePlate>,
    settings: Option<SceneSettings<'a>>,
    #[serde(rename = "substitutedSettings", skip_serializing_if = "Vec::is_empty")]
    substituted_settings: Vec<&'a str>,
    #[serde(rename = "filamentSlots", skip_serializing_if = "Option::is_none")]
    filament_slots: Option<ares_core::FilamentSlots>,
    #[serde(rename = "modelFile", skip_serializing_if = "Option::is_none")]
    model_file: Option<ModelFileInfo>,
}

#[derive(Serialize)]
struct SceneObject<'a> {
    id: u32,
    name: &'a str,
    filament: Option<i32>,
    #[serde(rename = "enableSupport")]
    enable_support: Option<bool>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    options: BTreeMap<String, String>,
    volumes: Vec<SceneVolume<'a>>,
    instances: Vec<SceneInstance>,
    #[serde(rename = "usedFilaments")]
    used_filaments: Vec<i32>,
    /// `ModelObject::is_mm_painted`: a model part has Color Painting.
    #[serde(rename = "mmPainted")]
    mm_painted: bool,
    /// `ModelObject::is_cut`: valid cut information is attached.
    #[serde(rename = "isCut")]
    is_cut: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SceneVolume<'a> {
    id: u32,
    name: &'a str,
    #[serde(rename = "type")]
    volume_type: &'static str,
    #[serde(flatten)]
    filaments: SceneVolumeFilaments,
    matrix: [f64; 16],
    vertex_offset: usize,
    vertex_count: usize,
    index_offset: usize,
    index_count: usize,
    /// `ModelVolume::is_splittable` (Model.cpp:2703-2710).
    splittable: bool,
    /// Precise Seam subtype wire name when `ModelVolume::is_precise_seam`.
    #[serde(rename = "preciseSeam", skip_serializing_if = "Option::is_none")]
    precise_seam: Option<&'static str>,
    /// `ModelVolume::is_text` / `is_svg` (`Model.hpp:1042-1043`).
    #[serde(rename = "isText", skip_serializing_if = "Option::is_none")]
    is_text: Option<bool>,
    #[serde(rename = "isSvg", skip_serializing_if = "Option::is_none")]
    is_svg: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneVolumeFilaments {
    pub(crate) filament: Option<i32>,
    pub(crate) effective_filament: i32,
    /// The Color Painting's timestamp, to redraw changed paint (`GLVolume::simple_render`).
    pub(crate) paint_timestamp: u64,
}

/// Color Painting's used filaments (`update_used_filaments`) below the project's filament count.
pub(crate) fn used_filaments(project: &Project, object: &ProjectObject) -> Vec<i32> {
    object.used_filaments(project.settings().filament.gcode.filament_colour.0.len())
}

pub(crate) fn volume_filaments(
    object: &ProjectObject,
    volume: &ares_core::ProjectVolume,
) -> SceneVolumeFilaments {
    SceneVolumeFilaments {
        filament: volume.filament(),
        effective_filament: volume.effective_filament(object),
        paint_timestamp: volume.mmu_segmentation_timestamp(),
    }
}

#[derive(Serialize)]
pub(crate) struct SceneInstance {
    id: [u32; 3],
    printable: bool,
    auto_drop: bool,
    matrix: [f64; 16],
}

#[derive(Serialize)]
pub(crate) struct ScenePlate {
    pub(crate) id: u32,
    /// The plate's origin in the plater scene; plater sessions only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) origin: Option<[f64; 2]>,
    /// `PartPlate::is_locked`; plater sessions only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) locked: Option<bool>,
    pub(crate) instances: Vec<[u32; 3]>,
}

#[derive(Serialize)]
struct SceneSettings<'a> {
    printer: &'a PrinterOptions,
    process: &'a ProcessOptions,
    filament: &'a FilamentOptions,
    project: &'a ProjectRuntimeOptions,
}

impl SceneMetadata<'_> {
    fn to_json(&self) -> String {
        serde_json::to_string(self).expect("scene metadata serializes")
    }
}

#[wasm_bindgen]
pub struct SceneData {
    metadata: String,
    positions: Vec<f32>,
    indices: Vec<u32>,
}

#[wasm_bindgen]
impl SceneData {
    #[wasm_bindgen(getter)]
    pub fn metadata(&self) -> String {
        self.metadata.clone()
    }

    #[wasm_bindgen(js_name = takePositions)]
    pub fn take_positions(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.positions)
    }

    #[wasm_bindgen(js_name = takeIndices)]
    pub fn take_indices(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.indices)
    }
}

#[wasm_bindgen(js_name = loadScene)]
pub fn load_scene(input: Vec<u8>, filename: String) -> Result<SceneData, JsValue> {
    scene_from_bytes_named(&filename, &input).map_err(|error| JsValue::from_str(&error.to_string()))
}

pub fn scene_from_bytes(input: &[u8]) -> Result<SceneData, SliceError> {
    match ares_core::InputFormat::detect(input) {
        ares_core::InputFormat::ThreeMf => {
            ares_core::load_project(input).map(|project| project_scene(&project))
        }
        ares_core::InputFormat::Step => {
            ares_core::load_step_project(input, "model", ares_core::CadImportOptions::default())
                .map(|project| cad_scene(&project, "step"))
        }
        ares_core::InputFormat::Stl | ares_core::InputFormat::Unknown => {
            ares_core::load_model(input).map(|model| model_scene(&model))
        }
    }
}

pub(crate) fn project_scene_data(project: &Project) -> SceneData {
    project_scene(project)
}

pub(super) fn cad_scene(project: &Project, format: &'static str) -> SceneData {
    pack_project_scene(project, format, Vec::new(), None, None)
}

pub(super) fn project_scene(project: &Project) -> SceneData {
    let plates = project
        .plates()
        .iter()
        .map(|plate| ScenePlate {
            id: plate.id(),
            origin: None,
            locked: None,
            instances: plate.instances().to_vec(),
        })
        .collect();
    project_scene_with_plates(project, plates, None)
}

/// `project`'s scene with `plates` in place of its loaded plates.
pub(crate) fn project_scene_with_plates(
    project: &Project,
    plates: Vec<ScenePlate>,
    filament_slots: Option<ares_core::FilamentSlots>,
) -> SceneData {
    pack_project_scene(project, "3mf", plates, filament_slots, None)
}

pub(super) fn pack_project_scene(
    project: &Project,
    format: &'static str,
    plates: Vec<ScenePlate>,
    filament_slots: Option<ares_core::FilamentSlots>,
    model_file: Option<ModelFileInfo>,
) -> SceneData {
    let include_settings = format == "3mf";
    let (total_vertices, total_triangles) = project
        .objects()
        .iter()
        .flat_map(|object| object.volumes())
        .fold((0usize, 0usize), |(vertices, triangles), volume| {
            let mesh = volume.mesh();
            (
                vertices + mesh.vertices().len(),
                triangles + mesh.triangles().len(),
            )
        });
    let mut positions = Vec::with_capacity(total_vertices * 3);
    let mut indices = Vec::with_capacity(total_triangles * 3);
    let objects = project
        .objects()
        .iter()
        .enumerate()
        .map(|(index, object)| {
            let volumes =
                object
                    .volumes()
                    .iter()
                    .map(|volume| {
                        let mesh = volume.mesh();
                        let vertex_offset = positions.len() / 3;
                        let index_offset = indices.len();
                        positions.extend(mesh.vertices().iter().flat_map(|vertex| {
                            [vertex.x as f32, vertex.y as f32, vertex.z as f32]
                        }));
                        indices.extend(mesh.triangles().iter().flatten());
                        SceneVolume {
                            id: volume.id(),
                            name: volume.name(),
                            volume_type: volume_type_name(volume.volume_type()),
                            filaments: volume_filaments(object, volume),
                            matrix: column_major(volume.transform()),
                            vertex_offset,
                            vertex_count: mesh.vertices().len(),
                            index_offset,
                            index_count: mesh.triangles().len() * 3,
                            splittable: volume.is_splittable(),
                            precise_seam: volume.precise_seam().map(|seam| seam.wire()),
                            is_text: volume.is_text().then_some(true),
                            is_svg: volume.is_svg().then_some(true),
                        }
                    })
                    .collect();
            SceneObject {
                id: object.id(),
                name: object.name(),
                volumes,
                filament: object.filament(),
                enable_support: object
                    .object_overrides()
                    .enable_support
                    .map(|enabled| enabled.0),
                options: project.object_options(index),
                instances: scene_instances(object),
                used_filaments: used_filaments(project, object),
                mm_painted: object.volumes().iter().any(|volume| volume.is_mm_painted()),
                is_cut: object.is_cut(),
            }
        })
        .collect();
    let settings = project.settings();
    let metadata = SceneMetadata {
        format,
        substituted_settings: project
            .config_substitutions()
            .iter()
            .map(|substitution| substitution.key.as_str())
            .collect(),
        filament_slots,
        objects,
        plates,
        model_file,
        settings: include_settings.then_some(SceneSettings {
            printer: &settings.printer,
            process: &settings.process,
            filament: &settings.filament,
            project: &settings.project,
        }),
    }
    .to_json();
    SceneData {
        metadata,
        positions,
        indices,
    }
}

pub(crate) fn scene_instances(object: &ProjectObject) -> Vec<SceneInstance> {
    object
        .instances()
        .iter()
        .map(|instance| SceneInstance {
            id: instance_identity(instance),
            printable: instance.printable(),
            auto_drop: instance.auto_drop(),
            matrix: column_major(instance.transform()),
        })
        .collect()
}

/// `[object_id, instance_id, identify_id]`, the saved plate identity of an instance.
pub(crate) fn instance_identity(instance: &ProjectInstance) -> [u32; 3] {
    [
        instance.object_id(),
        instance.instance_id(),
        instance.saved_identify_id().unwrap_or(0),
    ]
}

fn model_scene(model: &Model) -> SceneData {
    model_scene_with_name(model, "model")
}

pub(super) fn model_scene_with_name(model: &Model, object_name: &str) -> SceneData {
    let positions = model
        .triangles()
        .iter()
        .flat_map(|triangle| triangle.vertices().iter())
        .flat_map(|vertex| [vertex.x, vertex.y, vertex.z])
        .collect::<Vec<_>>();
    let vertex_count = positions.len() / 3;
    let identity = column_major(Transform3d::IDENTITY);
    let metadata = SceneMetadata {
        format: "stl",
        substituted_settings: Vec::new(),
        filament_slots: None,
        objects: vec![SceneObject {
            id: 1,
            name: object_name,
            filament: None,
            enable_support: None,
            options: BTreeMap::new(),
            volumes: vec![SceneVolume {
                id: 0,
                name: "model",
                volume_type: volume_type_name(ProjectVolumeType::ModelPart),
                filaments: SceneVolumeFilaments {
                    filament: None,
                    effective_filament: 1,
                    paint_timestamp: 0,
                },
                matrix: identity,
                vertex_offset: 0,
                vertex_count,
                index_offset: 0,
                index_count: vertex_count,
                splittable: model.is_splittable(),
                precise_seam: None,
                is_text: None,
                is_svg: None,
            }],
            instances: vec![SceneInstance {
                id: [1, 0, 0],
                printable: true,
                auto_drop: true,
                matrix: identity,
            }],
            used_filaments: vec![1],
            mm_painted: false,
            is_cut: false,
        }],
        plates: Vec::new(),
        model_file: None,
        settings: None,
    }
    .to_json();
    SceneData {
        metadata,
        positions,
        indices: (0..vertex_count as u32).collect(),
    }
}

fn volume_type_name(volume_type: ProjectVolumeType) -> &'static str {
    match volume_type {
        ProjectVolumeType::ModelPart => "ModelPart",
        ProjectVolumeType::NegativeVolume => "NegativeVolume",
        ProjectVolumeType::ParameterModifier => "ParameterModifier",
        ProjectVolumeType::SupportEnforcer => "SupportEnforcer",
        ProjectVolumeType::SupportBlocker => "SupportBlocker",
    }
}

/// Affine matrix in Three.js column-major order (`Geometry::Transformation::get_matrix`,
/// `Geometry.hpp:477`).
fn column_major(transform: Transform3d) -> [f64; 16] {
    transform.to_column_major()
}
