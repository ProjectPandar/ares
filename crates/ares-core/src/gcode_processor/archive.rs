use std::borrow::Cow;

use crate::Transform3d;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct SlicedArchiveObject {
    pub model_index: usize,
    pub name: String,
    pub identify_ids: Vec<u32>,
    pub bounds: [f64; 4],
    pub area: f32,
    pub layer_height: f32,
}

/// One used filament on a plate, mirroring upstream
/// `FilamentInfo` (`ProjectTask.hpp:37-58`): built per plate
/// from the processor's per-filament volumes
/// (`bbs_3mf.cpp:729-785`) and stamped from the resolved config
/// (`OrcaSlicer.cpp:7417-7426`). Plate JSON reads the id and
/// colour; slice_info reads the full record.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct FilamentInfo {
    pub(crate) id: u32,
    pub(crate) filament_type: String,
    pub(crate) color: String,
    pub(crate) filament_id: String,
    pub(crate) nozzle: FilamentNozzles,
    pub(crate) used_m: f64,
    pub(crate) used_g: f64,
    pub(crate) used_for_object: bool,
    pub(crate) used_for_support: bool,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct FilamentNozzles {
    pub(crate) group_ids: Vec<usize>,
    pub(crate) diameter: f64,
    pub(crate) volume: Cow<'static, str>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct MixedFilamentInfo {
    pub(crate) id: usize,
    pub(crate) filament_type: String,
    pub(crate) color: String,
    pub(crate) components: String,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SliceNozzle {
    pub(crate) id: usize,
    pub(crate) extruder: usize,
    pub(crate) diameter: String,
    pub(crate) volume: Cow<'static, str>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SliceInfoVectors {
    pub(crate) extruder_types: Vec<i32>,
    pub(crate) nozzle_volume_types: Vec<i32>,
    pub(crate) nozzle_diameters: Vec<f64>,
    pub(crate) has_multi_nozzle_extruder: bool,
    pub(crate) limit_filament_maps: Vec<u64>,
}

/// Per-layer filament sets merged into ranges, in map
/// iteration order (`GCode.cpp:4964-5015`).
pub(crate) type LayerFilaments = Vec<(Vec<u32>, Vec<(u32, u32)>)>;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PlateInstance {
    pub(crate) model_index: usize,
    pub(crate) instance_index: u32,
    pub(crate) transform: Transform3d,
    pub(crate) identify_id: u32,
    pub(crate) name: String,
    pub(crate) skipped: bool,
}

impl SlicedArchive {
    pub fn repair_id_offset(&self) -> u32 {
        self.stl_model
            .as_ref()
            .map_or(0, |model| model.cli_repair_id_offset)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SlicedArchive {
    pub objects: Vec<SlicedArchiveObject>,
    /// The ids of the sliced project's objects, in model order.
    pub(crate) model_order: Vec<u32>,
    pub(crate) plate_instances: Vec<PlateInstance>,
    pub layer_count: usize,
    pub filament_color: String,
    pub filament_type: String,
    pub filament_id: String,
    pub nozzle_diameter: f32,
    pub project_settings: Vec<u8>,
    pub(crate) json_bed_type: Cow<'static, str>,
    pub(crate) print_sequence_by_object: bool,
    pub(crate) enable_filament_dynamic_map: bool,
    pub(crate) has_filament_switcher: bool,
    #[serde(skip)]
    pub(crate) stl_model: Option<crate::project::export::SavedModel>,
    #[serde(skip)]
    pub(crate) arranged_layout: Option<crate::project::export::ArrangedExportLayout>,
    pub(crate) cli_plate_placement: crate::project::CliPlatePlacement,
    pub(crate) project_presets: Vec<crate::project::ProjectPreset>,
    pub(crate) label_object_enabled: bool,
    /// Object records carry the G-code object names (`bbs_3mf.cpp:8814-8824`).
    pub(crate) gcode_object_names: bool,
    pub(crate) timelapse_type: i32,
    pub(crate) support_used: bool,
    pub(crate) bbl_printer: bool,
    pub(crate) saved_single_nozzle_filament_map: Option<Vec<i32>>,
    pub(crate) resolved_filament_map: Vec<i32>,
    pub(crate) resolved_volume_map: Vec<i32>,
    pub(crate) filament_sequence: Vec<u32>,
    pub(crate) sequence_map: Option<Vec<i32>>,
    pub(crate) filament_map_mode: crate::ProjectFilamentMapMode,
    pub(crate) extruder_count: usize,
    pub(crate) saved_filament_maps: Option<Vec<i32>>,
    pub(crate) slice_info_vectors: SliceInfoVectors,
    pub(crate) used_nozzles: Option<Vec<SliceNozzle>>,
    pub(crate) first_extruder: i32,
    pub(crate) wipe_tower: Option<(u32, [f64; 4])>,
    pub(crate) layer_filaments: LayerFilaments,
    pub(crate) slice_filaments_info: Vec<FilamentInfo>,
    pub(crate) mixed_filaments_info: Vec<MixedFilamentInfo>,
    pub(crate) custom_gcodes: (
        std::collections::BTreeMap<i32, crate::CustomGCodeInfo>,
        String,
        String,
    ),
    pub(crate) statistics: Option<Vec<u8>>,
}

/// The package facts a session keeps from one successful plate slice for the
/// window sliced-file export (`Plater::export_gcode_3mf`), without the viewer
/// moves or the G-code (the page hands in the chosen plates' G-code at export).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WindowSliceSnapshot {
    pub archive: SlicedArchive,
    pub print_statistics: crate::PrintStatistics,
    pub normal_time: f64,
    pub initial_layer_time: f32,
    pub timelapse_warning_code: u8,
    pub bed_temperature_too_high: bool,
    pub nozzle_hrc_too_low: bool,
    pub traditional_timelapse_unsupported: bool,
}

impl WindowSliceSnapshot {
    /// Encodes the snapshot for a hand-over between engines (serde + postcard).
    pub fn to_handover_bytes(&self) -> Result<Vec<u8>, crate::SliceError> {
        if self.archive.stl_model.is_some() || self.archive.arranged_layout.is_some() {
            return Err(crate::SliceError::InvalidInput(
                "slice hand-over: plain-model or arranged snapshots are not supported".into(),
            ));
        }
        postcard::to_allocvec(self)
            .map_err(|error| crate::SliceError::InvalidInput(format!("slice hand-over: {error}")))
    }

    /// Decodes a buffer written by `to_handover_bytes`.
    pub fn from_handover_bytes(bytes: &[u8]) -> Result<Self, crate::SliceError> {
        postcard::from_bytes(bytes)
            .map_err(|error| crate::SliceError::InvalidInput(format!("slice hand-over: {error}")))
    }

    /// Takes the archive and the slice-summary facts out of a slice result.
    pub fn take_from(output: &mut crate::ProcessedGCode) -> Option<Self> {
        let archive = output.archive.take()?;
        Some(Self {
            archive,
            print_statistics: output.print_statistics,
            normal_time: output.result.print_statistics.normal_time,
            initial_layer_time: output.result.initial_layer_time,
            timelapse_warning_code: output.result.timelapse_warning_code,
            bed_temperature_too_high: output.result.bed_temperature_too_high,
            nozzle_hrc_too_low: output.result.nozzle_hrc_too_low,
            traditional_timelapse_unsupported: output.result.traditional_timelapse_unsupported,
        })
    }
}
