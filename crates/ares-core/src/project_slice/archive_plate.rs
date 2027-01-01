//! Headless `PartPlateList::store_to_3mf_structure` plate facts.

use crate::project::raw_settings::ProjectSettingsRaw;
use crate::{
    GCodeSink, GenerationMetadata, ProcessedGCode, SliceError, SlicerContext, StreamedGCode,
};

use super::{ProjectSource, perimeters, slice_plate, slice_plate_to_sink};

#[derive(Clone, Copy)]
pub(crate) enum ArchiveSource {
    Saved {
        config: SavedArchiveConfig,
        plate_members: bool,
    },
    PlainThreeMf,
    DirectStl,
}

impl ArchiveSource {
    pub(crate) fn saved(config: SavedArchiveConfig) -> Self {
        Self::Saved {
            config,
            plate_members: false,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum SavedArchiveConfig {
    Cli,
    CliRefreshed,
    Secure,
}

pub(crate) struct ArchivePlate {
    pub(crate) source: ArchiveSource,
    pub(crate) cli_plate_placement: crate::project::CliPlatePlacement,
    pub(crate) project_presets: Vec<crate::project::ProjectPreset>,
    pub(crate) objects: Vec<crate::SlicedArchiveObject>,
    pub(crate) model_order: Vec<u32>,
    pub(crate) plate_instances: Vec<crate::gcode_processor::PlateInstance>,
    pub(crate) layer_count: usize,
    pub(crate) filament_color: String,
    pub(crate) filament_type: String,
    pub(crate) filament_id: String,
    pub(crate) nozzle_diameter: f32,
    pub(crate) json_bed_type: &'static str,
    pub(crate) label_object_enabled: bool,
    pub(crate) enable_filament_dynamic_map: bool,
    pub(crate) gcode_object_names: bool,
    pub(crate) support_used: bool,
    pub(crate) bbl_printer: bool,
    pub(crate) saved_single_nozzle_filament_map: Option<Vec<i32>>,
    pub(crate) saved_filament_maps: Option<Vec<i32>>,
    pub(crate) slice_info_vectors: crate::gcode_processor::SliceInfoVectors,
    pub(crate) filament_nozzles: Vec<crate::gcode_processor::FilamentNozzles>,
    pub(crate) used_nozzles: Option<Vec<crate::gcode_processor::SliceNozzle>>,
    pub(crate) resolved_filament_map: Vec<i32>,
    pub(crate) resolved_volume_map: Vec<i32>,
    pub(crate) filament_sequence: Vec<u32>,
    pub(crate) sequence_map: Option<Vec<i32>>,
    pub(crate) filament_map_mode: crate::ProjectFilamentMapMode,
    pub(crate) extruder_count: usize,
    pub(crate) first_extruder: i32,
    pub(crate) wipe_tower: Option<(u32, [f64; 4])>,
    pub(crate) layer_filaments: crate::LayerFilaments,
    pub(crate) mixed_filaments_info: Vec<crate::gcode_processor::MixedFilamentInfo>,
    pub(crate) project_settings: ProjectSettingsRaw,
    pub(crate) stl_model: Option<crate::project::export::SavedModel>,
    pub(crate) custom_gcodes: (
        std::collections::BTreeMap<i32, crate::CustomGCodeInfo>,
        String,
        String,
    ),
}

#[inline(never)]
pub(crate) fn slice_source(
    project: ProjectSource<'_>,
    metadata: GenerationMetadata,
    record_moves: bool,
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    slice_source_inner(project, (metadata, record_moves), context, None, None)
}

pub(crate) fn slice_source_with_custom_gcodes(
    project: ProjectSource<'_>,
    metadata: GenerationMetadata,
    record_moves: bool,
    context: SlicerContext<'_>,
) -> Result<(ProcessedGCode, Vec<crate::gcode_processor::CustomGCodeItem>), SliceError> {
    let mut custom_gcodes = Vec::new();
    let output = slice_source_inner(
        project,
        (metadata, record_moves),
        context,
        None,
        Some(&mut custom_gcodes),
    )?;
    Ok((output, custom_gcodes))
}

pub(crate) fn slice_source_with_archive(
    project: ProjectSource<'_>,
    metadata: GenerationMetadata,
    record_moves: bool,
    context: SlicerContext<'_>,
    archive: Option<ArchiveSource>,
) -> Result<ProcessedGCode, SliceError> {
    slice_source_inner(project, (metadata, record_moves), context, archive, None)
}

#[inline(never)]
pub(crate) fn slice_source_to_sink(
    mut project: ProjectSource<'_>,
    generation: (GenerationMetadata, bool),
    mut context: SlicerContext<'_>,
    sink: &mut dyn GCodeSink,
) -> Result<StreamedGCode, SliceError> {
    let sliced_plate = project.sliced_plate.take();
    slice_plate_to_sink(
        generation,
        (&mut context, sink),
        (sliced_plate, None),
        None,
        |report, context| {
            let skip_modified_gcodes = context.skip_modified_gcodes();
            if let Some(profile) = project.profile.as_mut() {
                profile.enable_timelapse = context.enable_timelapse;
                profile.retained_refresh = profile
                    .retained_refresh
                    .map(|refresh| refresh.with_skip_modified_gcodes(skip_modified_gcodes));
            }
            project.refresh = project
                .refresh
                .map(|refresh| refresh.with_skip_modified_gcodes(skip_modified_gcodes));
            perimeters::prepare_post_layer_region_perimeters(
                ProjectSource {
                    filename: project.filename,
                    sliced_plate: report,
                    validate_post_process: project.validate_post_process
                        && context.normative_check(),
                    skip_modified_gcodes,
                    allow_mix_temp: context.allow_mix_temp(),
                    max_triangle_count: context.max_triangle_count,
                    custom_gcodes: context.custom_gcodes.take(),
                    downward: context.downward.take(),
                    hub_ams: context.hub_ams.take(),
                    orientation_diagnostic: context.orientation_diagnostic,
                    ..project
                },
                context,
            )
        },
    )
}

fn slice_source_inner(
    mut project: ProjectSource<'_>,
    generation: (GenerationMetadata, bool),
    mut context: SlicerContext<'_>,
    archive: Option<ArchiveSource>,
    plate_custom_gcodes: Option<&mut Vec<crate::gcode_processor::CustomGCodeItem>>,
) -> Result<ProcessedGCode, SliceError> {
    let sliced_plate = project.sliced_plate.take();
    slice_plate(
        generation,
        &mut context,
        (sliced_plate, plate_custom_gcodes),
        archive,
        |report, context| {
            let skip_modified_gcodes = context.skip_modified_gcodes();
            if let Some(profile) = project.profile.as_mut() {
                profile.enable_timelapse = context.enable_timelapse;
                profile.retained_refresh = profile
                    .retained_refresh
                    .map(|refresh| refresh.with_skip_modified_gcodes(skip_modified_gcodes));
            }
            project.refresh = project
                .refresh
                .map(|refresh| refresh.with_skip_modified_gcodes(skip_modified_gcodes));
            perimeters::prepare_post_layer_region_perimeters(
                ProjectSource {
                    filename: project.filename,
                    sliced_plate: report,
                    validate_post_process: project.validate_post_process
                        && context.normative_check(),
                    skip_modified_gcodes,
                    allow_mix_temp: context.allow_mix_temp(),
                    max_triangle_count: context.max_triangle_count,
                    custom_gcodes: context.custom_gcodes.take(),
                    downward: context.downward.take(),
                    hub_ams: context.hub_ams.take(),
                    orientation_diagnostic: context.orientation_diagnostic,
                    ..project
                },
                context,
            )
        },
    )
}
