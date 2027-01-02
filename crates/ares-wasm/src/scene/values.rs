//! The scene's JSON values.

use std::collections::BTreeMap;

use ares_core::{
    FilamentOptions, ModelFileInfo, PrinterOptions, ProcessOptions, ProjectRuntimeOptions,
};
use serde::Serialize;

use super::{PaintedChannels, SceneHealth, SceneVolumeFilaments};

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Serialize)]
pub(super) struct SceneMetadata<'a> {
    pub(super) format: &'static str,
    pub(super) objects: Vec<SceneObject<'a>>,
    pub(super) plates: Vec<ScenePlate>,
    pub(super) settings: Option<SceneSettings<'a>>,
    #[serde(rename = "substitutedSettings", skip_serializing_if = "Vec::is_empty")]
    pub(super) substituted_settings: Vec<&'a ares_core::ConfigSubstitution>,
    #[serde(rename = "filamentSlots", skip_serializing_if = "Option::is_none")]
    pub(super) filament_slots: Option<ares_core::FilamentSlots>,
    #[serde(rename = "modelFile", skip_serializing_if = "Option::is_none")]
    pub(super) model_file: Option<ModelFileInfo>,
    #[serde(rename = "plateRuleValues")]
    pub(super) plate_rule_values: BTreeMap<String, String>,
    #[serde(rename = "calibrationEdits", skip_serializing_if = "Option::is_none")]
    pub(super) calibration_edits: Option<&'a ares_core::CalibrationPresetEdits>,
    #[serde(rename = "printVolume")]
    pub(super) print_volume: ScenePrintVolume,
    #[serde(rename = "supportNormalZ")]
    pub(super) support_normal_z: f64,
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScenePrintVolume {
    #[serde(rename = "type")]
    pub(crate) kind: u8,
    pub(crate) xy_data: [f64; 4],
    pub(crate) z_data: [f64; 2],
    pub(crate) extruder_printable_heights: Option<[f32; 2]>,
}

impl ScenePrintVolume {
    pub(crate) fn from_shading(shading: &ares_core::PrintVolumeShading) -> Self {
        let (kind, xy_data, z_data) = match shading.bed {
            ares_core::PrintVolumeBed::Rectangle { min, max } => {
                (0, [min[0], min[1], max[0], max[1]], [0.0, shading.max_z])
            }
            ares_core::PrintVolumeBed::Circle { center, radius } => (
                1,
                [center[0], center[1], radius, 0.0],
                [
                    0.0,
                    if shading.max_z == f64::MAX {
                        f64::MAX
                    } else {
                        shading.max_z + 1e-4
                    },
                ],
            ),
            ares_core::PrintVolumeBed::Other => (2, [0.0; 4], [0.0; 2]),
        };
        Self {
            kind,
            xy_data,
            z_data,
            extruder_printable_heights: shading
                .extruder_printable_heights
                .map(|heights| [heights[0] as f32, heights[1] as f32]),
        }
    }
}

#[derive(Serialize)]
pub(super) struct SceneObject<'a> {
    pub(super) id: u32,
    pub(super) name: &'a str,
    pub(super) filament: Option<i32>,
    #[serde(rename = "enableSupport")]
    pub(super) enable_support: Option<bool>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) options: BTreeMap<String, String>,
    #[serde(rename = "layerConfigRanges")]
    pub(super) layer_config_ranges: Vec<crate::plater::layer_ranges::LayerRangeJson>,
    pub(super) volumes: Vec<SceneVolume<'a>>,
    pub(super) instances: Vec<SceneInstance>,
    #[serde(rename = "usedFilaments")]
    pub(super) used_filaments: Vec<i32>,
    /// `ModelObject::is_*_painted` per paint channel.
    pub(super) painted: PaintedChannels,
    /// `ModelObject::is_cut`: valid cut information is attached.
    #[serde(rename = "isCut")]
    pub(super) is_cut: bool,
    /// `ModelObject::has_connectors`: cut connector information is present.
    #[serde(rename = "hasCutConnectors")]
    pub(super) has_cut_connectors: bool,
    /// `GLGizmoSimplify::add_simplify_suggestion_notification` (one volume, >= 1,000,000 triangles).
    #[serde(rename = "simplifySuggestion")]
    pub(super) simplify_suggestion: bool,
    /// `ModelObject::layer_height_profile` has more than four values.
    #[serde(rename = "hasVariableLayer")]
    pub(super) has_variable_layer: bool,
    /// `Plater::layers_height_allowed()` for this object (`max_z() > SINKING_Z_THRESHOLD`).
    #[serde(rename = "layerHeightAllowed")]
    pub(super) layer_height_allowed: bool,
    #[serde(flatten)]
    pub(super) health: SceneHealth,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SceneVolume<'a> {
    pub(super) id: u32,
    pub(super) name: &'a str,
    #[serde(rename = "type")]
    pub(super) volume_type: &'static str,
    #[serde(flatten)]
    pub(super) filaments: SceneVolumeFilaments,
    pub(super) matrix: [f64; 16],
    pub(super) vertex_offset: usize,
    pub(super) vertex_count: usize,
    pub(super) index_offset: usize,
    pub(super) index_count: usize,
    /// `ModelVolume::is_splittable` (Model.cpp:2703-2710).
    pub(super) splittable: bool,
    pub(super) options: BTreeMap<String, String>,
    /// Precise Seam subtype wire name when `ModelVolume::is_precise_seam`.
    #[serde(rename = "preciseSeam", skip_serializing_if = "Option::is_none")]
    pub(super) precise_seam: Option<&'static str>,
    #[serde(rename = "sourceFile", skip_serializing_if = "str::is_empty")]
    pub(super) source_file: &'a str,
    #[serde(rename = "sourceInInches", skip_serializing_if = "is_false")]
    pub(super) source_in_inches: bool,
    #[serde(rename = "sourceInMeters", skip_serializing_if = "is_false")]
    pub(super) source_in_meters: bool,
    /// `ModelVolume::is_text` / `is_svg` (`Model.hpp:1042-1043`).
    #[serde(rename = "isText", skip_serializing_if = "Option::is_none")]
    pub(super) is_text: Option<bool>,
    #[serde(rename = "isSvg", skip_serializing_if = "Option::is_none")]
    pub(super) is_svg: Option<bool>,
    #[serde(flatten)]
    pub(super) health: SceneHealth,
    #[serde(rename = "partlyInside")]
    pub(super) partly_inside: bool,
}

#[derive(Serialize)]
pub(crate) struct SceneInstance {
    pub(super) id: [u32; 3],
    #[serde(rename = "identifyId")]
    pub(super) identify_id: u32,
    pub(super) printable: bool,
    pub(super) auto_drop: bool,
    pub(super) matrix: [f64; 16],
    #[serde(rename = "partlyInside", skip_serializing_if = "Vec::is_empty")]
    pub(crate) partly_inside: Vec<bool>,
}

#[derive(Serialize)]
pub(crate) struct ScenePlate {
    pub(crate) id: u32,
    /// `PartPlate::get_plate_name`; empty when unset.
    pub(crate) name: String,
    /// The plate's own `bed_type` metadata, else None (project bed type).
    #[serde(rename = "bedType", skip_serializing_if = "Option::is_none")]
    pub(crate) bed_type: Option<String>,
    /// The plate's origin in the plater scene; plater sessions only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) origin: Option<[f64; 2]>,
    /// `PartPlate::is_locked`; plater sessions only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) locked: Option<bool>,
    pub(crate) instances: Vec<[u32; 3]>,
    /// Instances on the plate that are outside it (`instance_outside_set`); plater sessions only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) outside: Vec<[u32; 3]>,
    /// `PartPlate::has_plate_settings` (`PartPlate.cpp:2734`): the plate sets a bed type, print
    /// sequence, first/other-layers sequences or spiral mode.
    #[serde(rename = "hasPlateSettings")]
    pub(crate) has_plate_settings: bool,
}

#[derive(Serialize)]
pub(super) struct SceneSettings<'a> {
    pub(super) printer: &'a PrinterOptions,
    pub(super) process: &'a ProcessOptions,
    pub(super) filament: &'a FilamentOptions,
    pub(super) project: &'a ProjectRuntimeOptions,
}

impl SceneMetadata<'_> {
    pub(super) fn to_json(&self) -> String {
        serde_json::to_string(self).expect("scene metadata serializes")
    }
}
