mod arachne;
pub mod arrangement;
mod base64;
pub mod bed_shape;
pub mod brim_ears;
mod brims;
mod cad;
mod calibration;
pub mod config_rules;
pub mod custom_gcode;
mod downward;
pub mod emboss;
mod extrusion_entity;
mod extrusions;
mod filament_mixer;
mod fill;
mod gcode_junction_deviation;
mod gcode_power_loss_recovery;
pub mod gcode_processor;
mod gcode_sink;
mod gcode_spiral_vase;
pub mod gcode_thumbnails;
mod generation;
mod geometry;
mod its_volume;
pub mod measure;
mod mesh_slicer;
mod model;

pub mod nlohmann_json;
mod options;
mod ostream;
pub(crate) mod parallel;
mod perimeters;
pub mod plater;
pub mod plugin;
mod print;
mod print_apply;
mod profiles;
mod project;
pub(crate) mod project_slice;
mod scalar_math;
mod segments;
mod slice_error;
mod slicer_context;
mod step;
mod stl;
mod stod;

pub use ares_cad::{CadImportOptions, NamedMesh};
pub use calibration::{
    CalibMode, CalibParams, CalibrationPresetEdit, CalibrationPresetEdits, FlowRateParams,
};
pub use config_rules::{
    ConfigChangeOutcome, ConfigRuleCall, ConfigRuleCallKind, ConfigRuleChange, ConfigRuleFacts,
    ConfigRuleOutcome, ConfigRulePage, PrinterRuleFacts, RuleRun, ValueChangeState,
    change_print_fff_config, open_print_fff_config, print_fff_rules,
};
pub use custom_gcode::{
    CustomGcodeInsertion, CustomGcodePlaceholderNode, ReservedKeywordMessage,
    contains_reserved_tags, custom_gcode_placeholders, insert_custom_gcode_placeholder,
    reserved_keyword_message,
};
pub use geometry::section_cut::{
    ClippingPlane, SectionCut, SectionCutOptions, SectionIsland, cut_mesh as cut_section_mesh,
};
pub use geometry::sinking_contour::sinking_contour_band;
pub use step::{
    StepImportOptions, load_step_model, load_step_model_from_meshes, load_step_project,
    load_step_project_from_meshes, step_meshes_from_parts, step_triangle_count,
};

pub use geometry::loop_subdivision::smooth_triangle_mesh;
pub use geometry::quadric_edge_collapse::{IndexedTriangleSet, its_quadric_edge_collapse};
pub use geometry::{ConvexHull3d, convex_hull_3d};

pub use bed_shape::{
    BED_FILE_MAX_BYTES, BED_FILE_MAX_SIZE_MB, BedShapeAccept, BedShapeDialog, BedShapeFieldError,
    BedShapeFileError, BedShapePage, bed_file_size_message, bed_file_too_large,
    bed_model_suffix_valid, bed_stl_contour, bed_texture_suffix_valid,
};
pub use downward::{
    DownwardMachine, DownwardMachineLoad, compatible_downward_machines, load_downward_machine,
};
pub use extrusion_entity::ExtrusionRole;
pub(crate) use gcode_processor::LayerFilaments;
pub use gcode_processor::{
    GCodeProcessorResult, MoveVertex, PrintEstimatedStatistics, PrintStatistics, ProcessedGCode,
    SlicedArchive, SlicedArchiveObject, WindowSliceSnapshot,
};
pub use gcode_sink::{
    FnSink, GCODE_OUTPUT_BLOCK_SIZE, GCodeSink, IoWriteSink, StreamedGCode, fn_sink,
};
pub use gcode_thumbnails::{
    GCodeThumbnailDefinition, GCodeThumbnailFormat, ThumbnailData, ThumbnailParseError,
    parse_thumbnail_definitions, thumbnail_error_string,
};
pub use generation::{GenerationMetadata, ORCA_SLICER_COMPATIBILITY_VERSION};
pub use model::{Model, Point3, Triangle, ZBounds};
pub use options::bed_exclusion;
pub use options::object_table::categories::{
    SimpleSettingData, all_visible_options, object_category_settings, object_table_key,
    part_category_settings, part_table_key, visible_options,
};
pub use options::object_table::{ObjectTableColumn, ObjectTableColumnType};
pub use options::registry::{
    OptionDefinition, OptionGuiType, OptionMetadata, OptionMode, OptionValueKind,
    extruder_option_keys, extruder_retract_keys, filament_option_keys,
    filament_options_with_variant, filament_retract_keys, option_cli_spellings, option_definition,
    option_definitions, option_metadata, option_metadata_table, print_config_def_json,
    print_options_with_variant, printer_extruder_options, printer_options_with_variant_1,
    printer_options_with_variant_2,
};
pub use options::search::search_settings;
pub use options::{
    AmsCounts, ArcFittingMode, AuthorizationType, BedExcludeVolumeMode, BedTemperatureFormula,
    CliFilamentMaps, ConfigOverrides, CsvTable, DefaultBedType, DifferentExtrudersSupport,
    ExtruderIndexIdMapLookup, ExtruderType, ExtruderTypes, ExtruderVariantLists,
    FilamentGCodeSourceOptions, FilamentOptions, FilamentPrintSourceOptions,
    FilamentRegionSourceOptions, FilamentRetractOverrideOptions, FilamentTypeDisplay, FlatMatrix,
    FloatOrPercent, GCodeFlavor, GCodeOptions, ImexToolLayout, InputShaperType,
    MachineEnvelopeOptions, Millimeters, MultiToMulti2Update, MultiToMultiUpdate, NozzleType,
    NozzleVolumeType, NozzleVolumeTypes, Nullable, NullableFloats, NullableInts,
    NullableNozzleTypes, NullablePrinterTechnologies, ObjectOptionOverrides, ObjectOptions,
    OrcaBool, OrcaBools, OrcaFloat, OrcaFloatOrPercents, OrcaFloats, OrcaInt, OrcaInts,
    OrcaPercents, OrcaString, OrcaStrings, OrcaUInt, Percent, Point2d, Point2dGroups, Point2dList,
    PowerLossRecoveryMode, PresetEdit, PresetMetadata, PrintHostType,
    PrinterExtruderMultipleFilamentUpdate, PrinterExtruderUpdate, PrinterGCodeSourceOptions,
    PrinterModel, PrinterNotes, PrinterOptions, PrinterRemainingOptions, PrinterStructure,
    PrinterTechnologies, PrinterTechnology, ProcessBrimType, ProcessCounterboreHoleBridging,
    ProcessDraftShield, ProcessEnsureVerticalShellThickness, ProcessExtraBridgeLayer,
    ProcessFuzzySkinMode, ProcessFuzzySkinType, ProcessGCodeSourceOptions, ProcessGapFillTarget,
    ProcessInfillPattern, ProcessInternalBridgeFilter, ProcessIroningType, ProcessNoiseType,
    ProcessObjectSourceOptions, ProcessOptions, ProcessPerimeterGenerator, ProcessPrintOrder,
    ProcessPrintSequence, ProcessPrintSourceOptions, ProcessRegionSourceOptions,
    ProcessSeamPosition, ProcessSeamScarfType, ProcessSkirtType, ProcessSlicingMode,
    ProcessSupportBasePattern, ProcessSupportInterfacePattern, ProcessSupportStyle,
    ProcessSupportType, ProcessTimelapseType, ProcessTopSurfaceExpansionDirection,
    ProcessWallDirection, ProcessWallSequence, ProcessWipeTowerWallType, ProjectBedType,
    ProjectFilamentMapMode, ProjectGCodeSourceOptions, ProjectPresetSourceOptions,
    ProjectPrimeVolumeMode, ProjectPrintSourceOptions, ProjectRuntimeOptions, ProjectSettings,
    RammingParameters, RawOverhangFanThreshold, RegionOptionOverrides, RegionOptions,
    RetractLiftEnforce, RetractLiftEnforces, SliceOptions, SpaceTuple, ThumbnailDefinitions,
    VariantStride, WipeTowerType, ZHopType, ZHopTypes, is_printer_option_key,
};
pub use options::{
    BeltRotationAxis, FanDirection, FilamentPresetSourceOptions, ImexVizTheme,
    ProcessAdaptiveInfillGradient, ProcessAdaptiveInfillMode, ProcessCenterOfSurfacePattern,
    ProcessSurfaceFillOrder, ProcessToolChangeOrdering, RemapAxis,
};
pub use options::{
    cli_scalar_uses_legacy, cxx_stof, decode_config_value, decode_config_value_by_key,
    decode_float_or_percent_vector, decode_numeric_vector, decode_string_vector,
    encode_config_value, encode_config_value_by_key, normalize_cli_scalar_operand,
    scalar_float_prefix, scalar_int_prefix,
};
pub use options::{layer_range_accepts, object_accepts, part_accepts};
pub use plater::{
    ArrangeScope, ArrangeSettings, Clipboard, CoordinateType, CutConnectorEntry,
    CutConnectorValidation, CutContourOptions, CutDowel, CutDowelShape, CutFrame, CutGroove,
    CutGrooveCut, CutGrooveMetrics, CutGroovePreviewPart, CutOneSidedConnector,
    CutOrientedConnector, CutPlacement, CutPlacementChoice, CutPlaneCutLine, CutPlaneDragMove,
    CutPlaneDragRotate, CutPlaneState, CutPlug, CutPlugShape, CutPlugStyle, CutSection,
    CutSeparate, CutSnap, DeleteVolumeOutcome, ExtruderSwitchTag, FilamentSlot, FilamentSlotEdit,
    FilamentSlots, FilamentTarget, FixModelFailure, FixModelReport, FlushData, FlushNozzle,
    FlushingVolumes, InstanceFrame, LayOnFacePlane, LayerHeightProfileEdit,
    LayerHeightProfileEditResult, LayerSequence, LayerSliderMode, MESH_BOOLEAN_WARNING,
    MeshBooleanOperation, MeshBooleanOutcome, MeshBooleanRequest, NozzleCountDialog,
    NozzleCountPrinter, NozzleCountRow, NozzleCountState, ObjectInfoRepair, ObjectInfoReport,
    ObjectInfoSelection, ObjectOrder, ObjectTableCell, ObjectTableColumnDef, ObjectTableOptionEdit,
    ObjectTableOutcome, ObjectTablePasteCell, ObjectTablePasteInput, ObjectTablePastePlan,
    ObjectTableRequest, ObjectTableRow, ObjectTableRowRef, ObjectTableRowType,
    ObjectTableSideCategory, ObjectTableSideOption, ObjectTableSidePanel, ObjectTableSnapshot,
    ObjectTableSort, ObjectTableSortColumn, ObjectTableValue, PASTE_MULTI_CELL_WARNING,
    PASTE_SAME_COLUMN_WARNING, PaintBrushPress, PaintSample, PaintStep, PaintTool, PaintedFacets,
    PartType, PlacementNotices, PlateFilamentGrouping, PlateGrouping, PlateImexGhost,
    PlateImexModes, PlateImexState, PlateImexZones, PlateSequences, PlateSpiralMode,
    PlateSpiralModeChoice, PlateValidationOutcome, PlaterEdits, PlaterPlate, PlaterSession,
    PlaterSlice, PlaterSnapshot, PlaterValidation, PositionEdit, PreparedGeometry, PrimitiveShape,
    PrimitiveSizeField, ProcessExtruderSwitch, PurgeModePrinter, PurgeModeState, ScaleEdit,
    SceneRuleFacts, SelectionGeometry, SelectionKey, SelectionMode, SelectionOperation,
    SlotPalette, SpiralVaseNotice, StlFile, StlImportOptions, closest_facet, create_primitive_mesh,
    lay_on_face_planes, lay_on_face_rotation, recalculate_flushing_volumes, slice_plater_plate,
    slice_plater_with_profiles, validate_plater_plate, validate_plater_with_profiles,
};
pub use print::validate::{validate_print, validate_project_plate, validate_stl};
pub use print::warnings::{
    BedFilamentMismatch, ObjectRef, PrintWarning, SlicingNotificationType, ValidationWarning,
    WarningLevel, WarningLink,
};

pub use profiles::entry::load_settings::{
    slice_obj_with_load_settings_processed, slice_stl_with_load_settings_for_export,
};
pub use profiles::entry::{export_assembly_3mf, export_assembly_stls, slice_assembly};
pub use project::assembly::{Assembly, AssemblyError, AssemblyFile, AssemblyList};
pub use project::obj::MtlLookup;
pub use project::texture_import;
pub use project::{PlatePictureSet, PlatePictures};
pub use project_slice::center_of_mass;
pub use project_slice::gcode_emit::sliced_export_filename;
pub use project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
pub use project_slice::inspect_project::{
    CliInspectOptions, load_cli_inspect_project, load_cli_inspect_project_from_models,
    load_cli_inspect_project_with_options, load_cli_inspect_project_with_overrides,
};
pub use project_slice::option_stl::{
    slice_cli_stl_with_defaults, slice_cli_stl_with_defaults_processed,
    slice_cli_stl_with_defaults_processed_with_overrides,
    slice_imported_stl_with_defaults_processed,
    slice_imported_stl_with_defaults_processed_with_overrides, slice_stl_named_validated,
    slice_stl_validated,
};
pub use project_slice::{
    HeightProfileSmoothingParams, LayerHeightEditAction, LayerHeightEditStamp, LayerHeightTexture,
    LayerHeightTextureLevel, SlicedStlPlate, StlPlateFailure, adjust_layer_height_profile,
    generate_adaptive_layer_height_profile, slice_stl_models_with_load_settings,
    smooth_layer_height_profile,
};

pub use options::{LexicalError, cli_int_vector_element, nil_sentinel_serialization_error};
pub use plater::{
    GroundFace, GroundFaceOutcome, OrientationCost, OrientationDiagnostic, OrientationReport,
};
pub use profiles::Placement;
pub use profiles::published::{
    PublishResolvedColumn, PublishablePrinterOption, PublishedSlotRequest,
    collect_dirty_settings_keys, filter_published_config, normalize_filament_type,
    publish_base_key, publish_filament_columns, publish_filament_columns_config,
    publish_filament_local_to_file, publish_key_index, publish_match_variant,
    publish_material_base_name, publish_mixed_keys, publish_normalize_material_entries,
    publish_resolved_column, publish_structural_keys, publishable_printer_keys,
    publishable_printer_retraction_options, publishable_printer_z_hop_options,
    resolve_published_extruder_slot, resolve_published_extruder_slot_with,
};
pub use profiles::{
    AmsNoticeCode, AmsSyncMode, AmsSyncProject, AmsSyncRequest, AmsSyncResult, AmsSyncState,
    AmsTray, AmsTrayMapping, AmsTrayNotice, AmsTrayRef, AutoCalculateFlush, HubAmsDevice,
    OpenedOrigin, OpenedPreset, OpenedPresetDocument, OpenedPresets, OpenedValue,
    ProjectEmbeddedPreset,
};
pub use profiles::{
    BedAssets, BedFile, BedPart, BundleMetadata, CliPresetProject, CliProfileSliceRequest,
    ComposedProfile, Composition, CurrentPrinter, FilamentSlotState, FilteredPresets,
    GuiModelFileRequest, GuiProfileSliceRequest, GuideFilament, GuideModel, InstalledPrinters,
    LoadSettingsFile, LoadSettingsRequest, LoadSettingsSliceRequest, MergedProfile,
    MergedProfileMetadata, MissingParent, MixedSlots, ParsedPresetBundle, PresetCatalogHandle,
    PresetDocumentError, PresetExportArchive, PresetExportChoices, PresetExportKind,
    PresetExportRequest, PresetImportResult, PresetInheritanceSource, PresetValues,
    PrinterAssetFile, PrinterModelInfo, ProfileFragment, ProfileGroupMetadata, ProfileKind,
    ProfileRequest, ProfileSelection, ProfileSettings, ProfileSliceRequest, ProjectPresetWarning,
    ProjectPresetWarningKind, SanitizedPresetDocument, SelectablePrinter, SourceIdentity,
    VendorManifest, bed_assets, cli_printer_technology, compose_profile_fragments,
    export_cli_stl_settings, export_stl_settings, filter_compatible_presets, guide_models,
    import_preset_files, merge_profile_fragments, parse_bundle_metadata, parse_preset_bundle,
    parse_preset_json, preset_inheritance_source, printer_preset_variant_value,
    printer_technology_byte, profile_placed_loaded_project, profile_placed_project,
    profile_settings, sanitize_preset_document, slice_imported_stl_with_load_settings_processed,
    slice_with_load_settings, slice_with_load_settings_processed, slice_with_profiles,
    slice_with_profiles_processed, validate_stl_export_presets, validate_with_profiles,
    validate_with_profiles_processed,
};
pub use profiles::{
    CloneFilamentPresetsRequest, CloneFilamentPresetsResult, ClonePresetsResult,
    CreatePrinterPresetsRequest, CreatePrinterPresetsResult, CustomFilament, FilamentBaseChoice,
    FilamentCloneRow, FilamentCloneRowResult, FilamentCreateChoices, FilamentCreateInput,
    FilamentCreatePlan, FilamentEditGroup, FilamentEditInfo, FilamentIdEntry, GeneratedPreset,
    NO_TRANSFER_VARIANT_MESSAGE, PRINTER_NAME_EXISTS_MESSAGE, PROJECT_UNSAVED_QUESTION,
    PresetChangeRow, PresetCollectionState, PresetConfig, PresetDeletePrompt, PresetInfo,
    PresetNameCheck, PresetNameContext, PresetNameStatus, PresetOutcome, PresetRecord, PresetRef,
    PresetSaveOptions, PresetSelection, PresetTransfer, PrinterCreateChoice, PrinterCreateChoices,
    PrinterCreateInput, PrinterCreateOptions, PrinterCreatePlan, PrinterFilamentChoice,
    PrinterPage2Choices, PrinterPage2Model, PrinterPage2Presets, PrinterPresetRow,
    ProjectPresetPrompt, RowVariant, SAVE_PRESET_CHOICE_KEY, SAVE_PROJECT_CHOICE_KEY,
    SystemPresetRefusal, TransferSwitch, TransferTarget, UnsavedAction, UnsavedLeave,
    UserPresetForPrinter, add_process_columns_for_new_tools, all_digits,
    clone_presets_for_filament, create_printer_presets, filament_alias_exists,
    filament_blocked_keys, filament_create_choices, filament_create_id, filament_create_id_step,
    filament_create_name, filament_create_plan, filament_edit_groups, filament_vendors_sorted,
    generate_process_presets_data, load_preset_bundle, preset_can_delete, preset_change_rows,
    preset_check_name, preset_config, preset_delete_prompt, preset_dirty_options,
    preset_dirty_options_deep, preset_dirty_options_with_count, preset_info, preset_keep_config,
    preset_name_taken, preset_save_as, preset_save_as_with_options, preset_saved_config,
    preset_temperature_warning, preset_transfer, printer_create_choices,
    printer_create_filament_failed_message, printer_create_missing_filament_message,
    printer_create_missing_process_message, printer_create_name_exists, printer_create_options,
    printer_create_plan, printer_create_process_failed_message, printer_page2_choices,
    printer_page2_presets, process_config, process_dirty_options, process_save_as,
    process_save_as_with_options, project_preset_prompt, remembered_preset_action,
    remove_special_key, save_needs_name_dialog, unsaved_header, update_custom_filaments,
};
pub use profiles::{LoadedPresetSources, PresetVendorMiss, ProjectPresetLookup};
pub use profiles::{NativeRefreshFile, NativeRefreshPresets, slice_with_load_settings_and_refresh};
pub use profiles::{
    slice_cli_with_profiles_validated, slice_with_profiles_processed_validated,
    slice_with_profiles_processed_validated_with_custom_gcodes, slice_with_profiles_validated,
};
pub use project::BrimPoint;
pub use project::ReplaceVolumeOutcome;
pub use project::is_bbl_family_3mf_input;
pub use project::pretty_json_with_nlohmann_floats;
pub use project::{
    AmfLoadError, ArchiveBrowseEntry, AssembleArchiveAssets, AssembleExportRequest,
    CliAssembleExportRequest, CliModel, CliModelLoad, CliSavedSlicedProject, CliTransformTarget,
    CliUnsliced3mf, ConfigSubstitution, CustomGCodeInfo, CustomGCodeMode, CutConnector,
    CutConnectorAttributes, CutConnectorShape, CutConnectorStyle, CutConnectorType, ImportedStl,
    LayerConfigRange, LayerRangeBoundSide, LoadStrategy, LoadedModelFile, MeshHealth,
    ModelFileDecisions, ModelFileFormat, ModelFileInfo, ModelUnitHint, ModelUnitScale,
    PaintChannel, PlateMetadata, Point3d, PreciseSeamType, ProcessSettingsClipboard, Project,
    ProjectInstance, ProjectMesh, ProjectModel, ProjectObject, ProjectVolume, ProjectVolumeType,
    PublishedConfig, PublishedExport, PublishedExtruderLayout, PublishedMaterialEntry,
    PublishedOpenReport, SavedExportOptions, SavedPrinterIdentity, SavedSlicedReplacement,
    SavedStlExportOptions, SettingsArrange, StlArrangeOptions, StlExport, StlUnit, ThreeMfImport,
    ThreeMfImportDecision, ThreeMfImportInfo, ThreeMfOrigin, Transform3d, UpwardMachineInput,
    UpwardMachineSource, WindowStlExport, WindowStlFile, WindowStlTarget, ZipArchiveReader,
    apply_cli_transforms, edit_layer_range_bound, export_3mf, export_arranged_sliced_3mf,
    export_assembled_project_3mf, export_cli_assemble_3mf, export_imported_stl_3mf,
    export_imported_stl_3mf_with_arrange_options, export_imported_stl_3mf_with_orientation,
    export_imported_stl_3mf_with_overrides, export_imported_stl_3mf_with_refresh,
    export_imported_stl_models_3mf, export_imported_stl_models_3mf_with_arrange_options,
    export_imported_stl_models_3mf_with_custom_gcodes, export_project_3mf, export_project_settings,
    export_project_settings_with_catalog, export_project_stls, export_saved_sliced_3mf,
    export_saved_sliced_3mf_with_gcode, export_saved_stl_project,
    export_saved_stl_project_from_project, export_sliced_3mf, export_stl,
    export_stls_arranged_cli_with_source_paths, export_stls_arranged_from_imported,
    export_stls_with_presets, export_stls_with_source_paths, finish_model_file, import_three_mf,
    is_published_3mf_archive, is_saved_project_input, leaf_name, load_project,
    pad_wipe_tower_positions, paint_summary, paint_summary_json, parse_layer_range_bound,
    parse_published_metadata_pairs, parse_published_metadata_pairs_with_substitutions,
    print_object_id, print_object_id_for_project, project_config_substitutions, read_model_file,
    read_model_file_geometry, read_step_geometry, read_step_geometry_from_meshes,
    read_three_mf_geometry, replace_invalid_utf8, saved_project_is_bbl_family,
    saved_project_is_empty, uses_model_file, validate_project_version, validate_stl_preset_stages,
};
pub use project_slice::{
    CliPlateFailure, CliPlateFailureKind, CliPlatesRequest, CliPlatesSettings,
    CliProjectSliceRequest, CliUpwardMachine, DirectProjectSliceRequest, PrintVolumeBed,
    PrintVolumeShading, ResidentProjectOutput, ResidentProjectSlice, SliceDataError, SliceDataLoad,
    SlicedPlate, print_volume_shading, slice_cli_project_plate_validated,
    slice_cli_project_plate_validated_to_sink, slice_cli_project_plate_validated_with_catalog,
    slice_cli_project_plate_validated_with_catalog_to_sink, slice_cli_project_plate_with_refresh,
    slice_cli_project_plates, slice_cli_project_plates_to_sink,
    slice_project_plate_processed_validated, slice_project_plate_processed_validated_with_catalog,
    slice_project_plate_processed_validated_with_custom_gcodes, slice_project_plate_validated,
    slice_project_plate_validated_to_sink, slice_project_plate_validated_with_catalog,
    slice_project_plate_with_archive,
};
pub use project_slice::{
    slice_project, slice_project_plate, slice_project_plate_processed,
    slice_project_plate_processed_to_sink, slice_project_plate_processed_with_catalog,
    slice_project_plate_to_sink, slice_project_plate_with_catalog,
};
pub(crate) use segments::Point2;
pub use slice_error::{
    FlowSpacingError, PresetAdmissionError, PresetAdmissionReason, PresetFileFailure,
    PresetOptionFailure, PrintValidationKind, SliceError, ValidationData,
};
pub use slicer_context::{
    CancelToken, CliArrangeMode, CliSavedProjectTransform, GCodeDiagnostic, SavedProjectDiagnostic,
    SliceDataFallback, SlicerContext, SlicingStatus, TreeSupportDiagnostic,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputFormat {
    ThreeMf,
    Stl,
    Step,
    Unknown,
}

impl InputFormat {
    pub fn detect(input: &[u8]) -> Self {
        if input.starts_with(b"PK\x03\x04") {
            Self::ThreeMf
        } else if step::looks_like_step(input) {
            Self::Step
        } else if input.trim_ascii_start().starts_with(b"solid") {
            Self::Stl
        } else {
            Self::Unknown
        }
    }
}

/// Whether `input` is a loadable `.oltp`: `load_stl(..., 256)` succeeds and
/// the resulting mesh has facets (`Model.cpp:355-356`; `Format/STL.cpp:18-30`).
pub fn validate_oltp_stl(input: &[u8]) -> bool {
    stl::load_oltp(input).is_ok_and(|loaded| !loaded.triangles.is_empty())
}

pub fn load_model(input: impl AsRef<[u8]>) -> Result<Model, SliceError> {
    let bytes = input.as_ref();
    if bytes.is_empty() {
        return Err(SliceError::EmptyInput);
    }
    match InputFormat::detect(bytes) {
        InputFormat::Step => step::load_step_model(bytes, CadImportOptions::default()),
        _ => load_stl_model(bytes).map(|loaded| loaded.model),
    }
}

fn load_stl_model(input: &[u8]) -> Result<stl::LoadedStl, SliceError> {
    if input.is_empty() {
        return Err(SliceError::EmptyInput);
    }

    match InputFormat::detect(input) {
        InputFormat::Stl => stl::load(input),
        InputFormat::ThreeMf => Err(SliceError::InvalidInput(
            "3MF project input must be loaded with load_project".to_owned(),
        )),
        InputFormat::Step => Err(SliceError::InvalidInput(
            "STEP input must be loaded with load_step_project".to_owned(),
        )),
        InputFormat::Unknown => stl::load(input),
    }
}

pub async fn slice(input: impl AsRef<[u8]>, options: SliceOptions) -> Result<Vec<u8>, SliceError> {
    // The byte-only API requires a concrete bed for temperature selection.
    // Validated entries leave Default Plate (PrintConfig.cpp:607) to Print::validate.
    if let Some(value) = options.values().get("curr_bed_type") {
        let bed = value
            .as_str()
            .ok_or_else(|| SliceError::InvalidInput("curr_bed_type must be a string".to_owned()))?;
        if options::first_layer_bed_temperature_key_for(bed).is_none() {
            return Err(SliceError::InvalidInput(
                "curr_bed_type has an invalid value".to_owned(),
            ));
        }
    }
    project_slice::option_stl::slice(input.as_ref(), "input.stl", &options, false)
        .map_err(project_slice::option_stl::byte_api_error)
}
