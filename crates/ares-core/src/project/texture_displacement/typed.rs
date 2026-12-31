//! Typed layer/options view of the stored `TextureDisplacement` JSON.

use serde_json::{Map, Value};

use super::{TEXTURE_DISPLACEMENT_MAX_LAYERS, TextureDisplacement};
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
            let mut layer = TextureDisplacementLayer {
                slot: i64(j, "slot", 0) as i32,
                name: string(j, "name"),
                path: string(j, "path"),
                path_in_3mf: string(j, "path_in_3mf"),
                image_data: self.images.get(index).and_then(Option::clone),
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
        let mut out_options = Map::new();
        out_options.insert(
            "displace_border".into(),
            Value::Bool(options.displace_border),
        );
        out_options.insert("smooth_enabled".into(), Value::Bool(options.smooth_enabled));
        out_options.insert(
            "smooth_strength".into(),
            Value::from(f64::from(options.smooth_strength)),
        );
        out_options.insert(
            "smooth_iterations".into(),
            Value::from(options.smooth_iterations),
        );
        out_options.insert(
            "smooth_skip_border".into(),
            Value::Bool(options.smooth_skip_border),
        );
        out_options.insert("pipeline_v2".into(), Value::Bool(options.pipeline_v2));
        out_options.insert(
            "v2_refine_mm".into(),
            Value::from(f64::from(options.v2_refine_mm)),
        );
        out_options.insert("v2_regularize".into(), Value::Bool(options.v2_regularize));
        out_options.insert(
            "v2_max_triangles_k".into(),
            Value::from(options.v2_max_triangles_k),
        );
        out_options.insert("v2_relocate".into(), Value::Bool(options.v2_relocate));
        out_options.insert("v2_flip_edges".into(), Value::Bool(options.v2_flip_edges));
        out_options.insert(
            "color_mix_enabled".into(),
            Value::Bool(options.color_mix_enabled),
        );
        out_options.insert(
            "color_despeckle".into(),
            Value::from(options.color_despeckle),
        );
        out_options.insert(
            "color_mix_count".into(),
            Value::from(options.color_mix_count),
        );
        out_options.insert(
            "active_slot".into(),
            Value::from(options.active_slot.clamp(0, 7)),
        );
        out_options.insert(
            "panel_mode".into(),
            Value::from(options.panel_mode.clamp(0, 1)),
        );
        let mut json_layers = Vec::with_capacity(layers.len());
        let mut images = Vec::with_capacity(layers.len());
        for layer in layers {
            let mut j = Map::new();
            let slot = layer
                .slot
                .clamp(0, TEXTURE_DISPLACEMENT_MAX_LAYERS as i32 - 1);
            j.insert("slot".into(), Value::from(slot));
            j.insert("name".into(), Value::String(layer.name.clone()));
            j.insert("path".into(), Value::String(layer.path.clone()));
            j.insert(
                "path_in_3mf".into(),
                Value::String(layer.path_in_3mf.clone()),
            );
            j.insert("depth_mm".into(), Value::from(f64::from(layer.depth_mm)));
            j.insert(
                "tiling_scale".into(),
                Value::from(f64::from(layer.tiling_scale)),
            );
            j.insert(
                "rotation_deg".into(),
                Value::from(f64::from(layer.rotation_deg)),
            );
            j.insert(
                "offset".into(),
                Value::Array(vec![
                    Value::from(f64::from(layer.offset[0])),
                    Value::from(f64::from(layer.offset[1])),
                ]),
            );
            j.insert("invert".into(), Value::Bool(layer.invert));
            j.insert("midlevel".into(), Value::from(f64::from(layer.midlevel)));
            j.insert("smoothing".into(), Value::from(f64::from(layer.smoothing)));
            j.insert("edge_smoothing".into(), Value::Bool(layer.edge_smoothing));
            j.insert(
                "edge_smoothing_amount".into(),
                Value::from(f64::from(layer.edge_smoothing_amount)),
            );
            j.insert(
                "auto_connect_islands".into(),
                Value::Bool(layer.auto_connect_islands),
            );
            j.insert("tile_enabled".into(), Value::Bool(layer.tile_enabled));
            j.insert(
                "tile_method".into(),
                Value::from(if layer.tile_method == TextureTileMethod::MirroredRepeat {
                    1
                } else {
                    0
                }),
            );
            j.insert(
                "projection_method".into(),
                Value::from(projection_value(layer.projection_method)),
            );
            j.insert("blend_mode".into(), Value::from(layer.blend_mode as i64));
            j.insert("color_enabled".into(), Value::Bool(layer.color_enabled));
            j.insert(
                "lscm_seam_angle_deg".into(),
                Value::from(f64::from(layer.lscm_seam_angle_deg)),
            );
            j.insert(
                "island_padding_mm".into(),
                Value::from(f64::from(layer.island_padding_mm)),
            );
            j.insert(
                "view_project_right".into(),
                Value::Array(
                    layer
                        .view_project_right
                        .iter()
                        .map(|v| Value::from(f64::from(*v)))
                        .collect(),
                ),
            );
            j.insert(
                "view_project_up".into(),
                Value::Array(
                    layer
                        .view_project_up
                        .iter()
                        .map(|v| Value::from(f64::from(*v)))
                        .collect(),
                ),
            );
            j.insert(
                "view_project_projective".into(),
                Value::Bool(layer.view_project_projective),
            );
            j.insert(
                "view_project_matrix".into(),
                Value::Array(
                    layer
                        .view_project_matrix
                        .iter()
                        .map(|v| Value::from(f64::from(*v)))
                        .collect(),
                ),
            );
            let mut edges = Vec::new();
            for (a, b) in &layer.lscm_seam_edges {
                edges.push(Value::from(*a));
                edges.push(Value::from(*b));
            }
            j.insert("lscm_seam_edges".into(), Value::Array(edges));
            j.insert(
                "islands".into(),
                Value::Array(
                    layer
                        .islands
                        .iter()
                        .map(|island| {
                            Value::Array(vec![
                                Value::from(f64::from(island.offset[0])),
                                Value::from(f64::from(island.offset[1])),
                                Value::from(f64::from(island.rotation_deg)),
                                Value::from(f64::from(island.scale)),
                            ])
                        })
                        .collect(),
                ),
            );
            j.insert(
                "island_groups".into(),
                Value::Array(
                    layer
                        .island_groups
                        .iter()
                        .map(|v| Value::from(*v))
                        .collect(),
                ),
            );
            j.insert(
                "lscm_uv_overrides".into(),
                Value::Array(
                    layer
                        .lscm_uv_overrides
                        .iter()
                        .map(|(key, uv)| {
                            Value::Array(vec![
                                Value::from(*key),
                                Value::from(f64::from(uv[0])),
                                Value::from(f64::from(uv[1])),
                            ])
                        })
                        .collect(),
                ),
            );
            json_layers.push(Value::Object(j));
            images.push(layer.image_data.clone());
        }
        let mut root = Map::new();
        root.insert("version".into(), Value::from(1));
        root.insert("options".into(), Value::Object(out_options));
        root.insert("layers".into(), Value::Array(json_layers));
        self.json = Value::Object(root);
        self.images = images;
    }
}
