//! OrcaSlicer's plater model edits: instance move and rotate
//! (`Selection`, `GLCanvas3D::do_move` / `do_rotate`), the plate list
//! (`PartPlateList`) and per-plate slicing of the edited model. See
//! `docs/architecture/web-plater-move-rotate-arrange.md`.

mod auto_orient;
mod center_of_mass;
pub(crate) use auto_orient::apply_cli_orientation;
pub use auto_orient::{
    CoolingOrientation, OrientMesh, OrientParams, Orientation, OrientationCost,
    OrientationDiagnostic, OrientationReport, auto_orient, auto_orient_mesh,
};
pub use auto_orient::{auto_orient_instance, auto_orient_object};
mod align;
pub use align::{
    AlignParent, AlignType, DistributeType, PartsAlign, PartsDistribute, PartsSelectionMode,
};
mod arrange_job;
mod arrange_settings;
mod assemble;
mod cad;
mod calibration;
mod center;
mod clipboard;
mod clipboard_grid;
mod clipboard_placement;
mod clone_sort;
mod config_rules;
pub use config_rules::SceneRuleFacts;
mod coordinates;
mod current_plate;
mod custom_gcodes;
mod fill_bed;
mod overhang;
pub use custom_gcodes::LayerSliderMode;
mod cut;
pub use cut::{
    CutConnectorEntry, CutConnectorValidation, CutContourOptions, CutDowel, CutDowelShape,
    CutFrame, CutGroove, CutGrooveCut, CutGrooveMetrics, CutGroovePreviewPart,
    CutOneSidedConnector, CutOrientedConnector, CutPlacement, CutPlacementChoice, CutPlaneCutLine,
    CutPlaneDragMove, CutPlaneDragRotate, CutPlaneState, CutPlug, CutPlugShape, CutPlugStyle,
    CutSection, CutSeparate, CutSnap,
};
pub(crate) use cut::{CutConnectors, CutOutput, CutPlane, CutPlaneEdit};
mod delete_object;
pub use delete_object::DeleteVolumeOutcome;
mod drop;
mod edits;
mod emboss_surface;
mod emboss_svg;
mod emboss_text;
mod export;
mod filament;
mod flush_options;
pub use crate::project::{
    EmbossShape, EmbossStyle, EmbossStyleType, FontProp, HorizontalAlign, SvgFile,
    TextConfiguration, VerticalAlign,
};
pub use emboss_svg::{SvgMirrorAxis, SvgSource, SvgVolumeSettings, SvgVolumeUpdate};
pub use emboss_text::{TextFontMetadata, TextVolumeSettings, is_text_empty};
pub use filament::FilamentTarget;
pub(crate) use filament::{FilamentEdits, PaintEdits};
mod layer_height;
mod layer_ranges;
mod paint;
mod paint_stroke;
mod volume_config;
pub use layer_height::{LayerHeightProfileEdit, LayerHeightProfileEditResult};
pub use object_table::{
    ObjectTableCell, ObjectTableColumnDef, ObjectTableOptionEdit, ObjectTableOutcome,
    ObjectTablePasteCell, ObjectTablePasteInput, ObjectTablePastePlan, ObjectTableRequest,
    ObjectTableRow, ObjectTableRowRef, ObjectTableRowType, ObjectTableSideCategory,
    ObjectTableSideOption, ObjectTableSidePanel, ObjectTableSnapshot, ObjectTableSort,
    ObjectTableSortColumn, ObjectTableValue, PASTE_MULTI_CELL_WARNING, PASTE_SAME_COLUMN_WARNING,
};
pub use paint::{PaintBrushPress, PaintSample, PaintStep, PaintTool, PaintedFacets};
pub use paint_stroke::closest_facet;
mod lay_on_face;
mod printable;
pub use lay_on_face::{
    GroundFace, GroundFaceOutcome, LayOnFacePlane, lay_on_face_planes, lay_on_face_rotation,
};
pub(crate) use lay_on_face::{apply_ground_face, apply_ground_face_project, flatten_instance};
mod physical_slots;
pub(crate) use physical_slots::{NewSlot, SlotChange};
mod flushing_volumes;
mod mixed_slot;
mod slot_colour;
mod slot_remap;
mod slot_selection;
pub(crate) use flushing_volumes::FlushEdit;
pub use flushing_volumes::{FlushData, FlushNozzle, FlushingVolumes, recalculate_flushing_volumes};
pub(crate) use mixed_slot::MixedEdit;
pub use physical_slots::{FilamentSlot, FilamentSlotEdit, FilamentSlots, SlotPalette};
pub(crate) use slot_colour::{SlotColour, SlotEdit};
pub(crate) mod eigen;
mod extruder_switch;
mod initial_plate;
mod instances;
mod min_sphere;
mod mirror;
mod object_config;
mod object_table;
mod placement;
mod plate_grouping;
mod plate_list;
mod plate_lock;
mod plate_notices;
pub use extruder_switch::{ExtruderSwitchTag, ProcessExtruderSwitch};
pub(crate) use placement::validate_placement;
pub use placement::{PlacementNotices, PlateValidationOutcome};
pub(crate) use plate_notices::MIXED_FILAMENT_BROKEN_TEXT;
pub use plate_notices::{PlateNotices, incompatible_filaments_by_nozzle};
mod nozzle_stats;
pub use nozzle_stats::{NozzleCountDialog, NozzleCountPrinter, NozzleCountRow, NozzleCountState};
mod purge_mode;
pub use purge_mode::{PurgeModePrinter, PurgeModeState};
mod geometry;
pub use geometry::PreparedGeometry;
mod model_file;
mod part_file;
mod plate_sequences;
mod primitives;
pub use primitives::{PartType, PrimitiveShape, PrimitiveSizeField, create_primitive_mesh};
mod save;
mod scale;
mod scale_to_fit;
mod selection;
pub(crate) use selection::{SINKING_MIN_Z_THRESHOLD, SINKING_Z_THRESHOLD};
mod process_settings_clipboard;
mod replace_stl;
mod session;
mod simplify;
mod smooth_mesh;
pub use crate::project::ReplaceVolumeOutcome;
pub use process_settings_clipboard::ProcessSettingsTarget;
pub use smooth_mesh::smooth_mesh_error_notice;
mod slice;
mod slice_tower_fit;
mod snapshot;
mod spiral_vase;
mod split;
mod stl_files;
mod texture_displacement;
mod textured_import;
pub use stl_files::{StlFile, StlImportOptions};
pub use textured_import::TexturedImportApplied;
pub(crate) mod transformation;

pub use arrange_job::{ArrangeScope, ArrangeSettings};
pub(crate) use arrange_job::{
    arrange_cli_assembly, arrange_cli_plain_project, arrange_cli_plain_project_with_order,
    arrange_cli_project_plate, arrange_cli_saved_project, arrange_cli_stl,
    arrange_cli_stl_with_options, arrange_cli_stl_with_options_prepared, place_cli_assembly_list,
};
pub(crate) use arrange_job::{convex_hull_2d, instance_hull_frame};
pub use clipboard::Clipboard;
pub use coordinates::{CoordinateType, InstanceFrame, PositionEdit};
pub use edits::PlaterEdits;
pub(crate) use initial_plate::{
    initialize_slice_plates, reload_plate_membership_with_grid, reload_slice_plate_membership,
};
pub use overhang::selection_support_normal_z;
pub use plate_grouping::{PlateFilamentGrouping, PlateGrouping};
pub(crate) use plate_list::volume_extruders;
pub use plate_sequences::{LayerSequence, PlateSequences};
pub use scale::ScaleEdit;
pub use selection::{
    SelectionGeometry, SelectionKey, SelectionMode, SelectionOperation, SinkingContour,
};
pub use session::measure::{AssemblyMode, MeasureMode};
pub use session::menu_commands::ObjectOrder;
pub use session::{
    FixModelFailure, FixModelReport, MESH_BOOLEAN_WARNING, MeshBooleanOperation,
    MeshBooleanOutcome, MeshBooleanRequest, ObjectInfoRepair, ObjectInfoReport,
    ObjectInfoSelection, PlateImexGhost, PlateImexModes, PlateImexState, PlateImexZones,
    PlaterPlate, PlaterSession, TowerMoveNotice,
};
pub use slice::{
    PlaterSlice, PlaterValidation, slice_plater_plate, slice_plater_with_profiles,
    validate_plater_plate, validate_plater_with_profiles,
};
pub(crate) use slice_tower_fit::{cli_shrink_tower_bounds, fit_slice_wipe_tower};
pub use snapshot::PlaterSnapshot;
pub use spiral_vase::{PlateSpiralMode, PlateSpiralModeChoice, SpiralVaseNotice};
pub use texture_displacement::{
    TextureBakeOutcome, TextureDisplacementBakeVolume, TextureLibraryEntry, TexturePreviewOutcome,
    TexturePreviewPart, TexturePreviewRun,
};

/// No edits: the loaded model as it is.
pub(crate) static NO_EDITS: PlaterEdits = PlaterEdits::NONE;

/// Pre-assemble CLI tower-fit containment (`PartPlate::contain_instance_totally`,
/// `PartPlate.cpp:4496-4506`): the old first instance `(0, 0)` per plate before
/// `assemble_loaded_archive` replaces the model objects.
pub(crate) fn pre_assemble_plate_containment(
    project: &crate::Project,
) -> Result<Vec<bool>, crate::SliceError> {
    let session = PlaterSession::with_project(Vec::new(), project.clone());
    let config =
        crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig::new(
            project.settings(),
        )?;
    let zones = session.plates.imex_zones(&session.project, &config);
    (0..session.plates.plates.len())
        .map(|index| {
            session
                .plates
                .contains_totally(index, (0, 0), (&session.project, &config, &zones))
        })
        .collect()
}
