//! Scene data for the browser plater (`GLCanvas3D` volumes / `3DBed`):
//! project or STL meshes as flat buffers plus JSON metadata.

use std::collections::BTreeMap;

use ares_core::{
    FilamentOptions, Model, ModelFileInfo, PrinterOptions, ProcessOptions, Project, ProjectObject,
    ProjectRuntimeOptions, ProjectVolumeType, SliceError, Transform3d,
};
mod model_file;
pub use model_file::scene_from_bytes_named;
use serde::Serialize;
use wasm_bindgen::prelude::*;

mod paint;
use paint::PaintTimestamps;
pub(crate) use paint::{
    PaintedChannels, SceneVolumeFilaments, painted_channels, used_filaments, volume_filaments,
};
mod fields;

pub(crate) use fields::instance_identity;
use fields::{column_major, volume_type_name};
mod health;
pub(crate) use health::SceneHealth;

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
    #[serde(rename = "plateRuleValues")]
    plate_rule_values: BTreeMap<String, String>,
    #[serde(rename = "hasAssembleView")]
    has_assemble_view: bool,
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
    #[serde(rename = "layerConfigRanges")]
    layer_config_ranges: Vec<crate::plater::layer_ranges::LayerRangeJson>,
    volumes: Vec<SceneVolume<'a>>,
    instances: Vec<SceneInstance>,
    #[serde(rename = "usedFilaments")]
    used_filaments: Vec<i32>,
    /// `ModelObject::is_*_painted` per paint channel.
    painted: PaintedChannels,
    /// `ModelObject::is_cut`: valid cut information is attached.
    #[serde(rename = "isCut")]
    is_cut: bool,
    /// `ModelObject::layer_height_profile` has more than four values.
    #[serde(rename = "hasVariableLayer")]
    has_variable_layer: bool,
    #[serde(flatten)]
    health: SceneHealth,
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
    options: BTreeMap<String, String>,
    /// Precise Seam subtype wire name when `ModelVolume::is_precise_seam`.
    #[serde(rename = "preciseSeam", skip_serializing_if = "Option::is_none")]
    precise_seam: Option<&'static str>,
    /// `ModelVolume::is_text` / `is_svg` (`Model.hpp:1042-1043`).
    #[serde(rename = "isText", skip_serializing_if = "Option::is_none")]
    is_text: Option<bool>,
    #[serde(rename = "isSvg", skip_serializing_if = "Option::is_none")]
    is_svg: Option<bool>,
    #[serde(flatten)]
    health: SceneHealth,
}

#[derive(Serialize)]
pub(crate) struct SceneInstance {
    id: [u32; 3],
    #[serde(rename = "identifyId")]
    identify_id: u32,
    printable: bool,
    auto_drop: bool,
    matrix: [f64; 16],
    #[serde(rename = "assembleTransform")]
    assemble_transform: [f64; 16],
    #[serde(rename = "assembleOffset")]
    assemble_offset: [f64; 3],
    #[serde(rename = "assembleInitialized")]
    assemble_initialized: bool,
}

#[derive(Serialize)]
pub(crate) struct ScenePlate {
    pub(crate) id: u32,
    /// `PartPlate::get_plate_name`; empty when unset.
    pub(crate) name: String,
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
            ares_core::load_project(input).and_then(|project| project_scene(&project))
        }
        ares_core::InputFormat::Step => {
            ares_core::load_step_project(input, "model", ares_core::CadImportOptions::default())
                .and_then(|project| cad_scene(&project, "step"))
        }
        ares_core::InputFormat::Stl | ares_core::InputFormat::Unknown => {
            ares_core::load_model(input).map(|model| model_scene(&model))
        }
    }
}

pub(crate) fn project_scene_data(project: &Project) -> Result<SceneData, SliceError> {
    project_scene(project)
}

pub(super) struct SceneExtras {
    pub(super) filament_slots: Option<ares_core::FilamentSlots>,
    pub(super) model_file: Option<ModelFileInfo>,
    pub(super) plate_rule_values: BTreeMap<String, String>,
}

pub(super) fn cad_scene(project: &Project, format: &'static str) -> Result<SceneData, SliceError> {
    pack_project_scene(
        project,
        format,
        Vec::new(),
        SceneExtras {
            filament_slots: None,
            model_file: None,
            plate_rule_values: BTreeMap::new(),
        },
    )
}

pub(super) fn project_scene(project: &Project) -> Result<SceneData, SliceError> {
    let plates = project
        .plates()
        .iter()
        .enumerate()
        .map(|(index, plate)| ScenePlate {
            id: plate.id(),
            name: project.plate_name(index).to_owned(),
            origin: None,
            locked: None,
            instances: plate.instances().to_vec(),
        })
        .collect();
    project_scene_with_plates(project, plates, None, "3mf", BTreeMap::new())
}

/// `project`'s scene with `plates` in place of its loaded plates.
pub(crate) fn project_scene_with_plates(
    project: &Project,
    plates: Vec<ScenePlate>,
    filament_slots: Option<ares_core::FilamentSlots>,
    format: &'static str,
    plate_rule_values: BTreeMap<String, String>,
) -> Result<SceneData, SliceError> {
    pack_project_scene(
        project,
        format,
        plates,
        SceneExtras {
            filament_slots,
            model_file: None,
            plate_rule_values,
        },
    )
}

pub(super) fn pack_project_scene(
    project: &Project,
    format: &'static str,
    plates: Vec<ScenePlate>,
    extras: SceneExtras,
) -> Result<SceneData, SliceError> {
    let SceneExtras {
        filament_slots,
        model_file,
        plate_rule_values,
    } = extras;
    let include_settings = format == "3mf" || filament_slots.is_some();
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
                            options: project.volume_options_for_id(index, volume.id()),
                            precise_seam: volume.precise_seam().map(|seam| seam.wire()),
                            is_text: volume.is_text().then_some(true),
                            is_svg: volume.is_svg().then_some(true),
                            health: SceneHealth::of(volume.mesh_health()),
                        }
                    })
                    .collect();
            Ok(SceneObject {
                id: object.id(),
                name: object.name(),
                volumes,
                filament: object.filament(),
                enable_support: object
                    .object_overrides()
                    .enable_support
                    .map(|enabled| enabled.0),
                options: project.object_options(index),
                layer_config_ranges: crate::plater::layer_ranges::ranges_json(
                    object.layer_config_ranges(),
                )?,
                instances: scene_instances(object),
                used_filaments: used_filaments(project, object),
                painted: painted_channels(object),
                is_cut: object.is_cut(),
                has_variable_layer: object.has_variable_layer_height(),
                health: SceneHealth::of(object.mesh_health()),
            })
        })
        .collect::<Result<Vec<_>, SliceError>>()?;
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
        plate_rule_values,
        has_assemble_view: project.objects().iter().any(|object| {
            object
                .instances()
                .iter()
                .any(|instance| instance.assemble().is_some())
                || object
                    .volumes()
                    .iter()
                    .filter(|volume| {
                        volume.volume_type() == ares_core::ProjectVolumeType::ModelPart
                    })
                    .count()
                    > 1
        }),
        settings: include_settings.then_some(SceneSettings {
            printer: &settings.printer,
            process: &settings.process,
            filament: &settings.filament,
            project: &settings.project,
        }),
    }
    .to_json();
    Ok(SceneData {
        metadata,
        positions,
        indices,
    })
}

pub(crate) fn scene_instances(object: &ProjectObject) -> Vec<SceneInstance> {
    object
        .instances()
        .iter()
        .map(|instance| SceneInstance {
            id: instance_identity(instance),
            identify_id: instance.identify_id(),
            printable: instance.printable(),
            auto_drop: instance.auto_drop(),
            matrix: column_major(instance.transform()),
            assemble_transform: instance
                .assemble()
                .map(|(transform, _)| column_major(transform))
                .unwrap_or_else(|| column_major(Transform3d::IDENTITY)),
            assemble_offset: instance.assemble().map_or([0.0; 3], |(_, offset)| offset),
            assemble_initialized: instance.assemble().is_some(),
        })
        .collect()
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
        plate_rule_values: BTreeMap::new(),
        has_assemble_view: false,
        objects: vec![SceneObject {
            id: 1,
            name: object_name,
            filament: None,
            enable_support: None,
            options: BTreeMap::new(),
            layer_config_ranges: Vec::new(),
            volumes: vec![SceneVolume {
                id: 0,
                name: "model",
                volume_type: volume_type_name(ProjectVolumeType::ModelPart),
                filaments: SceneVolumeFilaments {
                    filament: None,
                    effective_filament: 1,
                    paint_timestamps: PaintTimestamps::default(),
                },
                matrix: identity,
                vertex_offset: 0,
                vertex_count,
                index_offset: 0,
                index_count: vertex_count,
                splittable: model.is_splittable(),
                options: BTreeMap::new(),
                precise_seam: None,
                is_text: None,
                is_svg: None,
                health: SceneHealth::none(),
            }],
            instances: vec![SceneInstance {
                id: [1, 0, 0],
                identify_id: 0,
                printable: true,
                auto_drop: true,
                matrix: identity,
                assemble_transform: identity,
                assemble_offset: [0.0; 3],
                assemble_initialized: false,
            }],
            used_filaments: vec![1],
            painted: PaintedChannels::default(),
            is_cut: false,
            has_variable_layer: false,
            health: SceneHealth::none(),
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
