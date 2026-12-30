use std::collections::BTreeMap;

use ares_core::{ProjectVolumeType, Transform3d};

use super::fields::{column_major, volume_type_name};
use super::{
    PaintTimestamps, PaintedChannels, SceneData, SceneHealth, SceneInstance, SceneMetadata,
    SceneObject, SceneVolume, SceneVolumeFilaments,
};

pub(crate) fn stl_scene(stl: &ares_core::IndexedStl, object_name: &str) -> SceneData {
    let positions = stl.vertices.iter().flatten().copied().collect::<Vec<_>>();
    let indices = stl.triangles.iter().flatten().copied().collect::<Vec<_>>();
    let vertex_count = stl.vertices.len();
    let identity = column_major(Transform3d::IDENTITY);
    let metadata = SceneMetadata {
        format: "stl",
        substituted_settings: Vec::new(),
        filament_slots: None,
        plate_rule_values: BTreeMap::new(),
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
                index_count: indices.len(),
                splittable: stl.splittable,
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
        indices,
    }
}
