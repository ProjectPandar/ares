use crate::{
    ConfigOverrides, GenerationMetadata, ProcessedGCode, Project, SliceError,
    geometry::CoordinateScale, project::effective_config::types::BoundedResolvedProjectConfig,
};

#[cfg(all(test, windows))]
pub(in crate::project_slice) const CONSTRAINED_TEST_STACK_SIZE: usize = 256 * 1024;

mod archive_plate;
mod belt;
pub(crate) use belt::kinematics::MachineFrameTransform;
mod bounds;
mod capabilities;
mod closing;
pub(crate) mod compatibility;
mod compensation;
mod consume;
pub(crate) use archive_plate::{
    ArchivePlate, ArchiveSource, SavedArchiveConfig, slice_source, slice_source_to_sink,
    slice_source_with_archive, slice_source_with_custom_gcodes,
};
pub(in crate::project_slice) use consume::slice_plate;
mod conical_overhang;
mod contour_z;
pub use contour_z::{ContouredPath, ContouredPaths};
mod curl_estimation;
pub use curl_estimation::{CurledExtrusions, CurledLayer};
pub use gcode_emit::motion::{CurledLine, DetectedOverhangs, LiftOverhangLayer};
mod elephant_foot;
pub(crate) mod extruders;
mod extrusion_coverage;
mod extrusion_islands;
mod fill_entities;
pub use fill_entities::{GeneratedInfill, GeneratedIroning, InfillPath};
pub(crate) mod gcode_emit;
mod group_fills;
mod hole_to_polyhole;
mod island_print_order;
mod largest_contours;
mod layers;
mod load_stages;
mod looped_intersections;
mod parameters;
mod path_simplification;
mod perimeter_plugin;
mod raft;
pub(crate) use perimeters::classic::shortest_path::chain_polylines;
pub(crate) use perimeters::is_perimeter_compatible;
pub(crate) mod inspect_project;
pub(crate) mod option_stl;
mod perimeters;
pub(crate) use perimeters::flow::{skirt_flow_width_spacing, support_and_interface_widths};
mod planning;
mod print_height;
pub(crate) use print_height::validate as validate_layer_heights;
mod pre_closing_unions;
mod prepare_infill;
mod pressure_equalizer;
mod profile;
pub(crate) use profile::{BrushDraft, smooth_current_layer_height_profile};
pub use profile::{
    HeightProfileSmoothingParams, LayerHeightEditAction, LayerHeightEditStamp, LayerHeightTexture,
    LayerHeightTextureLevel, adjust_layer_height_profile, generate_adaptive_layer_height_profile,
    smooth_layer_height_profile,
};
mod preset_stages;
pub(crate) use preset_stages::run as run_preset_stages;
mod profile_entry;
pub(crate) mod resident;
mod validated;
pub(crate) use profile_entry::validate_profile_source;
pub(crate) use profile_entry::{
    bed_center, center_profile_project, load_and_place, load_and_place_with_arrange_options,
};
pub use resident::{ResidentProjectOutput, ResidentProjectSlice};

pub use source::{CliUpwardMachine, SlicedPlate};
mod cli_plates;
pub(crate) use cli_plates::slice_saved_archive_plates;
mod cli_stl;
mod streaming;
pub use cli_plates::{
    CliPlateFailure, CliPlateFailureKind, CliPlatesRequest, CliPlatesSettings,
    slice_cli_project_plates, slice_cli_project_plates_to_sink,
};
pub use cli_stl::{
    SlicedStlPlate, StlPlateFailure, arranged_instance_placements,
    slice_stl_models_with_load_settings,
};
pub use streaming::{
    probe_slicedata_load, slice_cli_project_plate_validated_to_sink,
    slice_cli_project_plate_validated_with_catalog_to_sink, slice_project_plate_processed_to_sink,
    slice_project_plate_to_sink, slice_project_plate_validated_to_sink,
};
pub use validated::{
    CliProjectSliceRequest, DirectProjectSliceRequest, slice_cli_project_plate_validated,
    slice_cli_project_plate_validated_with_catalog, slice_cli_project_plate_with_refresh,
    slice_project_plate_processed_validated, slice_project_plate_processed_validated_with_catalog,
    slice_project_plate_processed_validated_with_custom_gcodes, slice_project_plate_validated,
    slice_project_plate_validated_with_catalog, slice_project_plate_with_archive,
};
pub(crate) use validated::{
    embedded_post_process_nonempty, slice_loaded_project_plate_with_archive, validate_post_process,
};

/// Loads the project for a selected-profile request without slicing it —
/// the same load path `prepare_profile_slice` uses, exposed for the
/// `profile_settings` view.
pub(crate) fn load_profile_project(source: &ProjectSource<'_>) -> Result<Project, SliceError> {
    if let Some(refresh) = source.refresh {
        return source
            .input
            .load(
                source.overrides,
                Some(refresh),
                source.system_catalog,
                (
                    source.validate_post_process,
                    source.skip_modified_gcodes,
                    None,
                    if source.filename.is_empty() {
                        source
                            .profile
                            .map(|profile| profile.filename)
                            .unwrap_or(refresh.filename)
                    } else {
                        source.filename
                    },
                ),
            )
            .map(|(project, _)| project);
    }
    let Some(profile) = source.profile else {
        return Err(SliceError::InvalidInput(
            "a selected profile is required".to_owned(),
        ));
    };
    profile_entry::load_with_profile(source, profile)
}

/// Loads the project and runs the CLI's loaded-preset compatibility and
/// flush-preparation stages when a selected profile is present.
pub(crate) fn load_profile_project_with_stages(
    source: &ProjectSource<'_>,
) -> Result<Project, SliceError> {
    let project = load_profile_project(source)?;
    if let Some(profile) = source.profile {
        run_preset_stages(
            &project,
            profile,
            source.overrides,
            source.input.has_embedded_3mf(),
        )?;
    }
    Ok(project)
}
mod centering;
mod raw_intersections;
mod region_slices;
pub use region_slices::RegionSurfaceKind;
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "pure O97 topology activates with seam placement")
)]
mod seam_candidates;
mod seam_placement;
mod shared;
mod simplification;
mod slice_ordering;
mod slicedata;
pub use slicedata::{SliceDataError, SliceDataLoad};
mod slicing_mode_intersections;
mod source;
mod state;
use source::ProjectBytes;
pub(crate) use source::{ProfileInput, ProjectInput, ProjectSource};
pub(crate) use state::{BedShape, Circle, PrintVolume, instance_partly_outside};
mod support_material;
pub use support_material::{InstalledSupport, SupportLayerView, SupportPath};
mod top_empty_layers;
mod top_surfaces;
mod volume_bounds;
mod volume_regions;
pub async fn slice_project(
    project: impl AsRef<[u8]>,
    metadata: GenerationMetadata,
    context: crate::SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    slice_project_plate(
        project,
        metadata,
        None,
        &ConfigOverrides::default(),
        context,
    )
    .await
}

/// Slices one plate of a multi-plate 3MF project. `plate` selects the plate
// by its `plater_id`; `None` selects the first plate.
pub async fn slice_project_plate(
    project: impl AsRef<[u8]>,
    metadata: GenerationMetadata,
    plate: Option<u32>,
    overrides: &ConfigOverrides,
    context: crate::SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    slice_project_plate_with_catalog(project, metadata, (plate, overrides), None, context).await
}
pub async fn slice_project_plate_with_catalog(
    project: impl AsRef<[u8]>,
    metadata: GenerationMetadata,
    (plate, overrides): (Option<u32>, &ConfigOverrides),
    system_catalog: Option<&crate::PresetCatalogHandle>,
    context: crate::SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    let mut gcode = Vec::new();
    streaming::slice_project_plate_to_sink_inner(
        project.as_ref(),
        DirectProjectSliceRequest {
            plate,
            overrides,
            system_catalog,
        },
        (metadata, false, false),
        context,
        &mut gcode,
    )?;
    Ok(gcode)
}

/// Slices one plate and also returns the `GCodeProcessorResult` move
/// vertices the processor pass records over the exported G-code.
pub async fn slice_project_plate_processed(
    project: impl AsRef<[u8]>,
    metadata: GenerationMetadata,
    plate: Option<u32>,
    overrides: &ConfigOverrides,
    context: crate::SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    slice_project_plate_processed_with_catalog(project, metadata, (plate, overrides), None, context)
        .await
}

pub async fn slice_project_plate_processed_with_catalog(
    project: impl AsRef<[u8]>,
    metadata: GenerationMetadata,
    (plate, overrides): (Option<u32>, &ConfigOverrides),
    system_catalog: Option<&crate::PresetCatalogHandle>,
    context: crate::SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    let mut gcode = Vec::new();
    let streamed = streaming::slice_project_plate_to_sink_inner(
        project.as_ref(),
        DirectProjectSliceRequest {
            plate,
            overrides,
            system_catalog,
        },
        (metadata, true, false),
        context,
        &mut gcode,
    )?;
    Ok(streamed.into_processed(gcode))
}

fn slice_plate_to_sink(
    generation: (GenerationMetadata, bool),
    (context, sink): (&mut crate::SlicerContext<'_>, &mut dyn crate::GCodeSink),
    (mut sliced_plate, plate_custom_gcodes): (
        Option<&mut SlicedPlate>,
        Option<&mut Vec<crate::gcode_processor::CustomGCodeItem>>,
    ),
    archive: Option<ArchiveSource>,
    prepare: impl FnOnce(
        Option<&mut SlicedPlate>,
        &mut crate::SlicerContext<'_>,
    ) -> Result<perimeters::layer_region::PreparedPostPerimeters, SliceError>,
) -> Result<crate::StreamedGCode, SliceError> {
    // Fresh-process equivalence for the `~`/`^` rotate_template joints
    // (`Fill.cpp:199-200`).
    group_fills::reset_rand_state();
    context.check_canceled()?;
    let walls = prepare(sliced_plate.as_deref_mut(), context)?;
    context.check_canceled()?;
    if archive.is_some()
        && context.uses_plugin_step(crate::plugin::SlicingPipelineStep::GCodePostProcess)
    {
        return Err(SliceError::UnsupportedProjectFeature(
            "GCodePostProcess with sliced 3MF export".to_owned(),
        ));
    }
    let walls = match walls {
        perimeters::layer_region::PreparedPostPerimeters::Loaded(state) => {
            return consume::emit_loaded(
                *state,
                generation,
                (context, sink),
                (sliced_plate, plate_custom_gcodes),
                archive,
            );
        }
        perimeters::layer_region::PreparedPostPerimeters::Classic(walls) => walls,
    };
    // `Print.cpp:3461-3481` prepares and fills each object in turn (`PrintObject.cpp:631,819`);
    // Ares prepares the infill of every object, then fills every object.
    for _ in &walls.objects {
        context.set_status(25, format_args!("Generating infill regions"), 0);
        context.check_canceled()?;
        context.set_status(35, format_args!("Generating infill toolpath"), 0);
        context.check_canceled()?;
    }
    let mut prepared = prepare_infill::prepare(walls, context.cancel_ref())?;
    context.check_canceled()?;
    if let Some((session, cancel)) = context.plugin_session() {
        prepare_infill::plugin::run(&mut prepared, session, cancel)?;
    }
    // `get_boundary` consumes current Top fill surfaces after prepare_infill
    // (`AvoidCrossingPerimeters.cpp:1116-1130`), not the classification snapshot.
    let top_surfaces = top_surfaces::extract(&prepared.predecessor.predecessor.predecessor);
    let mut filled = fill_entities::prepare(prepared, context)?;
    context.check_canceled()?;
    contour_z::prepare(&mut filled, context)?;
    context.check_canceled()?;
    contour_z::observe(&filled, context)?;
    let mut warnings = support_material::check_necessity(&filled, context)?;
    context.check_canceled()?;
    if let Some(sliced_plate) = sliced_plate.as_deref_mut() {
        // CLI:7150-7160 records warnings before export; a later error keeps them.
        sliced_plate.warnings.clone_from(&warnings);
    }
    let support_layers = support_material::generate(&filled, context)?;
    context.check_canceled()?;
    support_material::observe(&filled, &support_layers, context)?;
    let islands = extrusion_islands::prepare(filled);
    let mut ordered = island_print_order::prepare(islands, top_surfaces);
    ordered.support_layers = support_layers;
    ordered.curled_lines = curl_estimation::estimate(&ordered, context.cancel_ref())?;
    context.check_canceled()?;
    path_simplification::apply(&mut ordered, context.cancel_ref())?;
    context.check_canceled()?;
    slicedata::load::overlay(&mut ordered, context)?;
    context.check_canceled()?;
    shared::expand_island_order(&mut ordered, context.reuses_shared_clone_geometry());
    curl_estimation::observe(&ordered, context)?;
    slicedata::snapshot(&ordered, &mut sliced_plate, context)?;
    if let Some(custom_gcodes) = plate_custom_gcodes {
        *custom_gcodes = ordered.plate_custom_gcodes();
    }
    let output = consume::consume_post_island_print_order(
        ordered,
        generation,
        (context, sink),
        &mut warnings,
        archive,
    );
    if let Some(sliced_plate) = sliced_plate {
        sliced_plate.warnings.clone_from(&warnings);
    }
    let mut output = output?;
    output.warnings = warnings;
    Ok(output)
}

struct PreparedPostClosing {
    project: Project,
    resolved: BoundedResolvedProjectConfig,
    config_block: Option<Vec<u8>>,
    scale: CoordinateScale,
    objects: Vec<closing::PostClosingPrintObject>,
    validation_warnings: Vec<&'static str>,
    loaded: Option<slicedata::load::LoadedSlice>,
}

struct PreparedPostRegions {
    project: Project,
    resolved: BoundedResolvedProjectConfig,
    config_block: Option<Vec<u8>>,
    scale: CoordinateScale,
    objects: Vec<region_slices::PostRegionPrintObject>,
    painting: Vec<region_slices::painted::ObjectRegions>,
    validation_warnings: Vec<&'static str>,
    loaded: Option<slicedata::load::LoadedSlice>,
}

impl CliUpwardMachine<'_> {
    pub(super) fn commit(self) -> Result<(), SliceError> {
        *self.report = match self.source {
            Some(original) => original.select(self.input)?,
            None => Vec::new(),
        };
        Ok(())
    }
}
