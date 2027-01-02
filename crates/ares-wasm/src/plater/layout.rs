use super::{PlaterSession, scene};
use crate::scene::{SceneInstance, ScenePlate, ScenePrintVolume};
use ares_core::Transform3d;
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// Instance matrices and plates after an edit (the scene without meshes).
#[derive(Serialize)]
struct Layout<'a> {
    objects: Vec<LayoutObject>,
    plates: Vec<ScenePlate>,
    /// `wipe_tower_x`, `wipe_tower_y`: the project config's tower position per plate.
    #[serde(rename = "wipeTower")]
    wipe_tower: (Vec<f64>, Vec<f64>),
    #[serde(rename = "filamentSlots")]
    filament_slots: ares_core::FilamentSlots,
    #[serde(rename = "filamentSettings", skip_serializing_if = "Option::is_none")]
    filament_settings: Option<&'a ares_core::FilamentOptions>,
    #[serde(rename = "plateRuleValues")]
    plate_rule_values: std::collections::BTreeMap<String, String>,
    #[serde(rename = "spiralVaseNotices", skip_serializing_if = "Vec::is_empty")]
    spiral_vase_notices: Vec<NoticeJson>,
    #[serde(rename = "wipeTowerNotices", skip_serializing_if = "Vec::is_empty")]
    tower_notices: Vec<TowerNoticeJson>,
    #[serde(rename = "plateInfoNotices", skip_serializing_if = "Vec::is_empty")]
    plate_info_notices: Vec<String>,
    #[serde(rename = "printVolume")]
    print_volume: ScenePrintVolume,
    #[serde(rename = "supportNormalZ")]
    support_normal_z: f64,
}

#[derive(Serialize)]
struct TowerNoticeJson {
    plate: u32,
    #[serde(rename = "overlapsObjects")]
    overlaps_objects: bool,
    level: &'static str,
    text: String,
}

#[derive(Serialize)]
struct NoticeJson {
    #[serde(rename = "objectId")]
    object_id: u32,
    #[serde(rename = "objectIndex")]
    object_index: usize,
    #[serde(rename = "objectName")]
    object_name: String,
    text: String,
}

/// An object's instances; the id follows an object an arrange sorts (`PartPlate.cpp:8389`).
#[derive(Serialize)]
struct LayoutObject {
    id: u32,
    instances: Vec<SceneInstance>,
    filament: Option<i32>,
    #[serde(rename = "enableSupport")]
    enable_support: Option<bool>,
    /// The object tab's keys the object holds.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    options: std::collections::BTreeMap<String, String>,
    /// `ModelObject::layer_config_ranges`.
    #[serde(rename = "layerConfigRanges")]
    layer_config_ranges: Vec<super::layer_ranges::LayerRangeJson>,
    volumes: Vec<LayoutVolume>,
    #[serde(rename = "usedFilaments")]
    used_filaments: Vec<i32>,
    painted: scene::PaintedChannels,
    #[serde(rename = "texturePainted")]
    texture_painted: [bool; 8],
    #[serde(rename = "hasVariableLayer")]
    has_variable_layer: bool,
    #[serde(rename = "layerHeightAllowed")]
    layer_height_allowed: bool,
}

/// Affine matrix in Three.js column-major order (`Geometry::Transformation::get_matrix`,
/// `Geometry.hpp:477`).
fn column_major(transform: Transform3d) -> [f64; 16] {
    transform.to_column_major()
}

#[derive(Serialize)]
struct LayoutVolume {
    id: u32,
    #[serde(flatten)]
    filaments: scene::SceneVolumeFilaments,
    /// The part's transform (`SceneVolume.matrix`), so volume-mode transforms reach the viewport.
    matrix: [f64; 16],
    options: std::collections::BTreeMap<String, String>,
    #[serde(rename = "partlyInside")]
    partly_inside: bool,
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = setObjectOption)]
    pub fn set_object_option(
        &mut self,
        object: usize,
        key: &str,
        value: Option<String>,
    ) -> Result<(), JsValue> {
        self.session
            .set_object_option(object, key, value.as_deref())
            .map_err(super::js_error)
    }

    #[wasm_bindgen(js_name = resetObjectOptions)]
    pub fn reset_object_options(&mut self, object: usize) -> Result<(), JsValue> {
        self.session
            .reset_object_options(object)
            .map_err(super::js_error)
    }

    #[wasm_bindgen(js_name = setObjectSupport)]
    pub fn set_object_support(
        &mut self,
        object: usize,
        enabled: Option<bool>,
    ) -> Result<(), JsValue> {
        self.session
            .set_object_support(object, enabled)
            .map_err(super::js_error)
    }

    /// Whether the object menu shows Flush Options for the object at `object`.
    #[wasm_bindgen(js_name = showsFlushOptions)]
    pub fn shows_flush_options(&self, object: usize) -> Result<bool, JsValue> {
        self.session
            .shows_flush_options(object)
            .map_err(super::js_error)
    }

    /// The edited instance matrices, plates and tower positions as JSON
    /// `{objects: [{instances}], plates, wipeTower: [x, y]}`.
    pub fn layout(&mut self) -> Result<String, JsValue> {
        self.session
            .reload_wipe_tower_positions()
            .map_err(super::js_error)?;
        let filament_slots = self.session.filament_slots();
        let spiral_vase_notices = self
            .session
            .take_spiral_vase_notices()
            .into_iter()
            .map(|notice| NoticeJson {
                object_id: notice.object_id,
                object_index: notice.object_index,
                object_name: notice.object_name,
                text: notice.text,
            })
            .collect();
        let tower_notices = self
            .session
            .take_tower_move_notices()
            .into_iter()
            .map(|notice| {
                let text = if notice.overlaps_objects {
                    format!(
                        "The prime tower on plate {} no longer fits where it was placed. There is no free space left on the plate for it, so it was moved onto an object.",
                        notice.plate
                    )
                } else {
                    format!(
                        "The prime tower on plate {} no longer fits where it was placed, so it was moved to free space on the plate.",
                        notice.plate
                    )
                };
                TowerNoticeJson {
                    plate: notice.plate,
                    overlaps_objects: notice.overlaps_objects,
                    level: if notice.overlaps_objects { "warning" } else { "regular" },
                    text,
                }
            })
            .collect();
        let plate_info_notices = self.session.take_plate_info_notices();
        let plate_rule_values = self.session.plate_rule_values().map_err(super::js_error)?;
        let project = self.session.project();
        let shading = ares_core::print_volume_shading(project).map_err(super::js_error)?;
        let layout = Layout {
            objects: project
                .objects()
                .iter()
                .enumerate()
                .map(|(index, object)| -> Result<LayoutObject, JsValue> {
                    let layer_config_ranges =
                        super::layer_ranges::ranges_json(object.layer_config_ranges())
                            .map_err(super::js_error)?;
                    Ok(LayoutObject {
                        id: object.id(),
                        instances: scene::apply_partly_inside(
                            scene::scene_instances(object),
                            &shading.partly_inside[index],
                        ),
                        filament: object.filament(),
                        enable_support: object
                            .object_overrides()
                            .enable_support
                            .map(|enabled| enabled.0),
                        options: project.object_options(index),
                        layer_config_ranges,
                        volumes: object
                            .volumes()
                            .iter()
                            .enumerate()
                            .map(|(volume_index, volume)| LayoutVolume {
                                id: volume.id(),
                                filaments: scene::volume_filaments(object, volume),
                                matrix: column_major(volume.transform()),
                                options: project.volume_options(index, volume_index),
                                partly_inside: shading.partly_inside[index]
                                    .iter()
                                    .any(|parts| parts[volume_index]),
                            })
                            .collect(),
                        used_filaments: scene::used_filaments(self.session.project(), object),
                        painted: scene::painted_channels(object),
                        has_variable_layer: object.has_variable_layer_height(),
                        layer_height_allowed: object.layer_height_allowed(),
                        texture_painted: scene::texture_painted(object),
                    })
                })
                .collect::<Result<Vec<_>, JsValue>>()?,
            plates: self.plates(),
            wipe_tower: self.session.tower_positions(),
            filament_settings: filament_slots
                .edited
                .then_some(&self.session.project().settings().filament),
            filament_slots,
            plate_rule_values,
            spiral_vase_notices,
            tower_notices,
            plate_info_notices,
            print_volume: ScenePrintVolume::from_shading(&shading),
            support_normal_z: self.session.selection_support_normal_z(),
        };
        Ok(serde_json::to_string(&layout).expect("plater layout serializes"))
    }
}
