//! The scene of a single STL model.

use std::collections::BTreeMap;

use ares_core::{Model, ProjectVolumeType, Transform3d};

use super::{
    SceneData, SceneInstance, SceneMetadata, SceneObject, SceneVolume, SceneVolumeFilaments,
    column_major, volume_type_name,
};

pub(super) fn model_scene(model: &Model) -> SceneData {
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
            name: "model",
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
                is_cut_connector: false,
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
            layer_ranges: Vec::new(),
        }],
        plates: Vec::new(),
        settings: None,
    }
    .to_json();
    SceneData {
        metadata,
        positions,
        indices: (0..vertex_count as u32).collect(),
    }
}
