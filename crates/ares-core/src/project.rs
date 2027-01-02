mod archive;
pub use archive::{ArchiveBrowseEntry, ZipArchiveReader};
mod brim_ear_points;
mod cut_connector;
pub use brim_ear_points::BrimPoint;
mod cut_information;
pub use cut_connector::{
    CutConnector, CutConnectorAttributes, CutConnectorShape, CutConnectorStyle, CutConnectorType,
};
pub(crate) use cut_connector::{column_major, rotation_transform};
pub(crate) use cut_information::CutIdentityUpdate;

mod domain;
pub(crate) use domain::assembly;
pub(crate) use domain::mixed_slots;
pub(crate) use domain::placement::instance_convex_hull_bbox;
pub(crate) use domain::split::SplitPreview;
pub(crate) use domain::{ConfigComposer, MappingOutcome, ProjectPreset, ProjectPresetKind};
pub(crate) use domain::{expand_filament_options, grow_opened_project_filaments};
pub(crate) mod amf;
pub(crate) mod drc;
pub(crate) mod effective_config;
pub(crate) mod export;
mod export_stl;
pub(crate) mod facets_annotation;
mod filament_sequence;
mod import;
mod indexed_winding;
pub(crate) mod json_float;
pub use json_float::pretty_json_with_nlohmann_floats;
mod layer_config_ranges;
mod layer_height_profiles;
mod load;
pub(crate) mod model_file;
mod model_identity;
mod model_settings;
pub(crate) mod obj;
pub use domain::texture_import;
pub(crate) use model_settings::Metadata;
pub use model_settings::{
    EmbossShape, EmbossStyle, EmbossStyleType, FontProp, HorizontalAlign, SvgFile,
    TextConfiguration, VerticalAlign,
};
mod model_xml;
mod numeric;
pub(crate) use numeric::{
    atof_decimal_point, parse_decimal_prefix_bytes, string_to_double_decimal_point,
};
mod official_attributes;
mod paint_summary;
pub(crate) mod plate_bounds;
pub(crate) mod plate_config;
mod plate_custom_gcodes;
mod plate_pictures;
pub(crate) mod preset_version;
mod property_tree;
pub(crate) mod raw_settings;
pub(crate) mod region_graph;
mod relationships;
mod settings_export;
pub use model_file::{
    LoadedModelFile, ModelFileDecisions, ModelFileFormat, ModelFileInfo, ModelUnitHint,
    ModelUnitScale, finish_model_file, leaf_name, read_model_file, uses_model_file,
};
mod geometry_file;
pub use geometry_file::{
    read_model_file_geometry, read_step_geometry, read_step_geometry_from_meshes,
    read_three_mf_geometry,
};
pub use settings_export::{
    SettingsArrange, export_project_settings, export_project_settings_with_catalog,
};
pub(crate) use settings_export::{
    export_loaded_project_settings, export_loaded_settings, export_prepared_settings, write_flush,
    write_preset_document,
};
mod transform;
mod upward_machine;
pub use upward_machine::{SavedPrinterIdentity, UpwardMachineInput, UpwardMachineSource};
mod xml;

pub use amf::AmfLoadError;
pub(crate) use archive::{ArchiveLimits, PackagePath, ProjectArchive};
pub(crate) use domain::connector_unit_bounds;
pub(crate) use domain::mixed_filament::{
    check_mixed_load, check_mixed_load_raw, embedded_mixed_metadata, inherits_group_warning,
};
pub use domain::process_settings::ProcessSettingsClipboard;
pub use domain::process_settings::ProcessSettingsTarget;
pub use domain::replace::ReplaceVolumeOutcome;
pub(crate) use domain::stl_units::PlainInstance;
pub(crate) use domain::svg::SvgVolumeData;
pub(crate) use domain::text::TextVolumeData;
pub use domain::{
    CliModel, CliModelLoad, CliTransformTarget, ImportedStl, MeshHealth, PaintChannel,
    PlateMetadata, Point3d, PreciseSeamType, Project, ProjectInstance, ProjectMesh, ProjectModel,
    ProjectObject, ProjectVolume, ProjectVolumeType, StlUnit, apply_cli_transforms,
    pad_wipe_tower_positions,
};
pub(crate) use domain::{
    CliPlatePlacement, FixSelection, InstancePvs, ModelSnapshot, ProjectFix, SelectedProfile,
    uses_plate_name,
};
pub(crate) use domain::{ContourCut, PartSelection};
pub(crate) use domain::{
    compute_colum_count, plate_dimensions, plate_origin_at, raw_stl_mesh_vertices,
};
pub use export::{
    AssembleArchiveAssets, AssembleExportRequest, CliAssembleExportRequest, CliSavedSlicedProject,
    CliUnsliced3mf, PublishedExport, SavedExportOptions, SavedSlicedReplacement, WindowStlExport,
    WindowStlFile, WindowStlTarget, export_3mf, export_arranged_sliced_3mf,
    export_assembled_project_3mf, export_cli_assemble_3mf, export_imported_stl_3mf,
    export_imported_stl_3mf_with_arrange_options, export_imported_stl_3mf_with_orientation,
    export_imported_stl_3mf_with_overrides, export_imported_stl_3mf_with_refresh,
    export_imported_stl_models_3mf, export_imported_stl_models_3mf_with_arrange_options,
    export_imported_stl_models_3mf_with_custom_gcodes, export_project_3mf, export_saved_sliced_3mf,
    export_saved_sliced_3mf_with_gcode, export_sliced_3mf, is_published_3mf_archive,
    print_object_id, print_object_id_for_project, validate_stl_preset_stages,
};
pub use export_stl::{
    SavedStlExportOptions, StlArrangeOptions, StlExport, export_project_stls,
    export_saved_stl_project, export_saved_stl_project_from_project, export_stl,
    export_stls_arranged_cli_with_source_paths, export_stls_arranged_from_imported,
    export_stls_with_presets, export_stls_with_source_paths, is_saved_project_input,
    saved_project_is_bbl_family, saved_project_is_empty,
};
pub use import::{
    LoadStrategy, ThreeMfImport, ThreeMfImportDecision, ThreeMfImportInfo, ThreeMfOrigin,
    import_three_mf,
};
pub use layer_config_ranges::{
    LayerConfigRange,
    edit::{LayerRangeBoundSide, edit_layer_range_bound, parse_layer_range_bound},
};
pub fn is_bbl_family_3mf_input(input: &[u8]) -> bool {
    load::is_bbl_family_archive(input).unwrap_or(false)
}

pub use load::{
    ConfigSubstitution, PublishedConfig, PublishedExtruderLayout, PublishedMaterialEntry,
    PublishedOpenReport, load_project, load_project_with, parse_published_metadata_pairs,
    parse_published_metadata_pairs_with_substitutions, project_config_substitutions,
};
pub(crate) use load::{
    LoadedProfileProject, load_project_for_profiles, load_project_with_preparation,
    read_embedded_project_settings, reject_empty_crash_slicing_vectors,
    reject_empty_slicing_vectors, with_load_cancel,
};
pub use paint_summary::{paint_summary, paint_summary_json, replace_invalid_utf8};
pub use plate_custom_gcodes::{CustomGCodeInfo, CustomGCodeMode};
pub use plate_pictures::{PlatePictureSet, PlatePictures};
pub use preset_version::validate_project_version;
pub use transform::Transform3d;
