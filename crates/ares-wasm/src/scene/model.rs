use std::collections::BTreeMap;

use ares_core::{Model, ProjectVolumeType, Transform3d};

use super::{
    PaintTimestamps, PaintedChannels, SceneData, SceneHealth, SceneInstance, SceneMetadata,
    SceneObject, SceneVolume, SceneVolumeFilaments, column_major, volume_type_name,
};

pub(super) fn model_scene(model: &Model) -> SceneData {
    model_scene_with_name(model, "model")
}

pub(crate) fn model_scene_with_name(model: &Model, object_name: &str) -> SceneData {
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
        calibration_edits: None,
        has_assemble_view: false,
        print_volume: super::ScenePrintVolume {
            kind: 2,
            xy_data: [0.0; 4],
            z_data: [0.0; 2],
            extruder_printable_heights: None,
        },
        support_normal_z: ares_core::plater::selection_support_normal_z(
            &ares_core::ProjectSettings::default(),
        ),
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
                partly_inside: false,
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
                partly_inside: Vec::new(),
            }],
            used_filaments: vec![1],
            painted: PaintedChannels::default(),
            is_cut: false,
            has_cut_connectors: false,
            simplify_suggestion: model.simplify_suggestion(),
            has_variable_layer: false,
            layer_height_allowed: false,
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
