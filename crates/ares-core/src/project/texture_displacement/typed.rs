//! Typed layer/options view of the stored `TextureDisplacement` JSON.

use serde_json::{Map, Value};

use super::TextureDisplacement;
mod helpers;
use crate::texture_displacement::{
    TextureDisplacementLayer, TextureDisplacementOptions, TextureTileMethod,
};
use helpers::*;

impl TextureDisplacement {
    pub(crate) fn options(&self) -> TextureDisplacementOptions {
        let empty = Map::new();
        let j = self
            .json
            .get("options")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        TextureDisplacementOptions {
            displace_border: bool(j, "displace_border", true),
            smooth_enabled: bool(j, "smooth_enabled", false),
            smooth_strength: f32(j, "smooth_strength", 0.3),
            smooth_iterations: i64(j, "smooth_iterations", 2) as i32,
            smooth_skip_border: bool(j, "smooth_skip_border", true),
            pipeline_v2: bool(j, "pipeline_v2", true),
            v2_refine_mm: f32(j, "v2_refine_mm", 0.0),
            v2_regularize: bool(j, "v2_regularize", false),
            v2_max_triangles_k: i64(j, "v2_max_triangles_k", -1) as i32,
            v2_relocate: bool(j, "v2_relocate", false),
            v2_flip_edges: bool(j, "v2_flip_edges", true),
            color_mix_enabled: bool(j, "color_mix_enabled", true),
            color_despeckle: i64(j, "color_despeckle", 2) as i32,
            color_mix_count: i64(j, "color_mix_count", 8) as i32,
            active_slot: i64(j, "active_slot", 0).clamp(0, 7) as i32,
            panel_mode: i64(j, "panel_mode", 0).clamp(0, 1) as i32,
        }
    }

    pub(crate) fn layers(&self) -> Vec<TextureDisplacementLayer> {
        let Some(items) = self.json.get("layers").and_then(Value::as_array) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            let Some(j) = item.as_object() else {
                continue;
            };
            let image = self.images.get(index).and_then(Option::clone);
            let image_crc32 = image.as_deref().map_or_else(
                || {
                    j.get("image_crc32")
                        .and_then(Value::as_u64)
                        .unwrap_or(0) as u32
                },
                |image| image.crc32(),
            );
            let mut layer = TextureDisplacementLayer {
                slot: i64(j, "slot", 0) as i32,
                name: string(j, "name"),
                path: string(j, "path"),
                path_in_3mf: string(j, "path_in_3mf"),
                image_data: image,
                image_crc32,
                depth_mm: f32(j, "depth_mm", 0.4),
                tiling_scale: f32(j, "tiling_scale", 12.5),
                rotation_deg: f32(j, "rotation_deg", 0.0),
                offset: vec2(j.get("offset"), [0.0, 0.0]),
                invert: bool(j, "invert", false),
                midlevel: f32(j, "midlevel", 0.0),
                smoothing: f32(j, "smoothing", 0.0),
                edge_smoothing: bool(j, "edge_smoothing", false),
                edge_smoothing_amount: f32(j, "edge_smoothing_amount", 0.5),
                auto_connect_islands: bool(j, "auto_connect_islands", true),
                tile_enabled: bool(j, "tile_enabled", true),
                tile_method: if i64(j, "tile_method", 0) == 1 {
                    TextureTileMethod::MirroredRepeat
                } else {
                    TextureTileMethod::Repeat
                },
                projection_method: projection(i64(j, "projection_method", 0)),
                view_project_right: vec3(j.get("view_project_right"), [1.0, 0.0, 0.0]),
                view_project_up: vec3(j.get("view_project_up"), [0.0, 1.0, 0.0]),
                view_project_projective: bool(j, "view_project_projective", false),
                view_project_matrix: [0.0; 12],
                preview_adjust: Default::default(),
                blend_mode: blend_mode(i64(j, "blend_mode", 0)),
                color_enabled: bool(j, "color_enabled", false),
                lscm_seam_angle_deg: f32(j, "lscm_seam_angle_deg", 30.0),
                island_padding_mm: f32(j, "island_padding_mm", -1.0),
                lscm_seam_edges: Vec::new(),
                islands: Vec::new(),
                island_groups: Vec::new(),
                lscm_uv_overrides: Vec::new(),
            };
            layer.view_project_matrix = parse_matrix(j);
            parse_edges(j, &mut layer.lscm_seam_edges);
            parse_islands(j, &mut layer.islands);
            parse_groups(j, &mut layer.island_groups);
            parse_overrides(j, &mut layer.lscm_uv_overrides);
            out.push(layer);
        }
        out
    }

    pub(crate) fn replace(
        &mut self,
        options: &TextureDisplacementOptions,
        layers: &[TextureDisplacementLayer],
    ) {
        let mut root = Map::new();
        root.insert("version".into(), Value::from(1));
        root.insert(
            "options".into(),
            serde_json::to_value(options).expect("texture displacement options serialize"),
        );
        root.insert(
            "layers".into(),
            serde_json::to_value(layers).expect("texture displacement layers serialize"),
        );
        self.json = Value::Object(root);
        self.images = layers
            .iter()
            .map(|layer| layer.image_data.clone())
            .collect();
    }
}
