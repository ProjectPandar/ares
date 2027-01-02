mod ams_sync;
mod bed_asset;
mod bed_assets;
mod bed_parts;
mod catalog;
pub(crate) use ams_sync::HubAmsSync;
pub use ams_sync::{
    AmsNoticeCode, AmsSyncMode, AmsSyncProject, AmsSyncRequest, AmsSyncResult, AmsSyncState,
    AmsTray, AmsTrayMapping, AmsTrayNotice, AmsTrayRef, AutoCalculateFlush, HubAmsDevice,
};
pub use bed_assets::{BedAssets, BedFile, bed_assets};
pub use bed_parts::BedPart;
pub(crate) mod compatible;
mod composition;
pub(crate) mod entry;
mod export;
mod settings;
mod source_identity;
pub use settings::{ProfileSettings, profile_settings};
pub use source_identity::SourceIdentity;
pub(in crate::profiles) mod full_fff_config;
mod import;
pub(crate) use import::project_profile_bundle;
mod load_settings;
mod preset_merge;
mod preset_normalization;
mod project_preset_warning;
mod project_refresh;
mod project_selection;
pub use project_refresh::{
    OpenedOrigin, OpenedPreset, OpenedPresetDocument, OpenedPresets, OpenedValue,
    ProjectEmbeddedPreset,
};
pub mod published;
pub(crate) use project_preset_warning::validate_project_presets;
pub use project_preset_warning::{ProjectPresetWarning, ProjectPresetWarningKind};
pub(crate) use project_refresh::filament_dev::COUNT_KEY as FILAMENT_DEV_COUNT_KEY;
pub(crate) use project_refresh::keys::is_printer_option_key as printer_option_key;
pub(crate) use project_refresh::{
    OpenedSelection, ProjectPresetPolicy, ProjectPresetRefresh, RetainedConnectionFields,
    SystemNames, apply_retained_preset_defaults, filament_definition_default_value,
    filament_preset_default_value, full_config_value, is_connection_option, is_filament_dev_key,
    is_filament_override_placeholder, loaded_filament_ordinary_values, preset_owns_option,
    select_imported_project_presets, set_filament_dev_options,
};
pub use project_selection::{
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
    add_process_columns_for_new_tools, all_digits, clone_presets_for_filament,
    create_printer_presets, filament_alias_exists, filament_blocked_keys, filament_create_choices,
    filament_create_id, filament_create_id_step, filament_create_name, filament_create_plan,
    filament_edit_groups, filament_vendors_sorted, generate_process_presets_data,
    load_preset_bundle, preset_can_delete, preset_change_rows, preset_check_name, preset_config,
    preset_delete_prompt, preset_dirty_options, preset_dirty_options_deep,
    preset_dirty_options_with_count, preset_info, preset_keep_config, preset_name_taken,
    preset_save_as, preset_save_as_with_options, preset_saved_config, preset_temperature_warning,
    preset_transfer, printer_create_choices, printer_create_filament_failed_message,
    printer_create_missing_filament_message, printer_create_missing_process_message,
    printer_create_name_exists, printer_create_options, printer_create_plan,
    printer_create_process_failed_message, printer_page2_choices, printer_page2_presets,
    process_config, process_dirty_options, process_save_as, process_save_as_with_options,
    project_preset_prompt, remembered_preset_action, remove_special_key, save_needs_name_dialog,
    unsaved_header, update_custom_filaments,
};
pub(crate) use project_selection::{
    FullFffGroups, loaded_catalog, number_filament_columns, project_embedded_presets,
};

mod filament_slots;
pub use filament_slots::{FilamentSlotState, MixedSlots};
mod fragment;
mod inheritance;

/// `Plater.cpp:1526-1535`, `PresetBundle.cpp:6145`: the window's sidebar keeps two empty AMS tables.
pub(crate) fn window_ams_counts() -> [String; 2] {
    ["1#0|4#0".to_owned(), "1#0|4#0".to_owned()]
}

pub use catalog::LoadedPresetSources;
pub(crate) use catalog::SelectionInput;
pub use catalog::{
    CurrentPrinter, GuideFilament, GuideModel, InstalledPrinters, PresetCatalogHandle,
    PresetInheritanceSource, PresetValues, PrinterModelInfo, SelectablePrinter,
    UserPresetForPrinter, VendorManifest, guide_models, preset_inheritance_source,
    printer_preset_variant_value,
};
pub(crate) use catalog::{VendorType, is_print_option};
pub use compatible::{FilteredPresets, MissingParent, filter_compatible_presets};
pub use composition::{
    ComposedProfile, ProfileGroupMetadata, ProfileSelection, compose_profile_fragments,
};
pub(crate) use entry::with_edited_profile_source;
pub use entry::{
    CliPresetProject, CliProfileSliceRequest, Composition, GuiModelFileRequest,
    GuiProfileSliceRequest, LoadSettingsSliceRequest, Placement, ProfileRequest,
    ProfileSliceRequest, cli_printer_technology, export_cli_stl_settings, export_stl_settings,
    printer_technology_byte, profile_placed_loaded_project, profile_placed_project,
    slice_cli_with_profiles_validated, slice_imported_stl_with_load_settings_processed,
    slice_with_load_settings, slice_with_load_settings_and_refresh,
    slice_with_load_settings_processed, slice_with_profiles, slice_with_profiles_processed,
    slice_with_profiles_processed_validated,
    slice_with_profiles_processed_validated_with_custom_gcodes, slice_with_profiles_validated,
    validate_with_profiles, validate_with_profiles_processed,
};
pub use export::{PresetExportArchive, PresetExportChoices, PresetExportKind, PresetExportRequest};
pub use fragment::{ProfileFragment, ProfileKind, merge_profile_fragments};
pub use import::{
    BundleMetadata, ParsedPresetBundle, PresetImportResult, PrinterAssetFile, import_preset_files,
    parse_bundle_metadata, parse_preset_bundle,
};
pub use inheritance::{MergedProfile, MergedProfileMetadata};
pub use load_settings::{
    LoadSettingsFile, LoadSettingsRequest, PresetDocumentError, PresetVendorMiss,
    ProjectPresetLookup, SanitizedPresetDocument, sanitize_preset_document,
    validate_stl_export_presets,
};
pub(crate) use load_settings::{
    project_for_3mf_export, project_for_3mf_export_with_plate, resolve_cli_preset,
};
pub use project_refresh::{NativeRefreshFile, NativeRefreshPresets};

pub(crate) fn without_utf8_bom(input: &[u8]) -> &[u8] {
    input.strip_prefix(b"\xef\xbb\xbf").unwrap_or(input)
}

/// `Config.cpp:875-918`: `ifs >> j` accepts a UTF-8 BOM and reads one JSON
/// value, ignoring trailing text after it.
pub(crate) fn parse_single_json<T: serde::de::DeserializeOwned>(
    json: &str,
) -> serde_json::Result<T> {
    let json = json.strip_prefix('\u{feff}').unwrap_or(json);
    let mut deserializer = serde_json::Deserializer::from_str(json);
    T::deserialize(&mut deserializer)
}

pub fn parse_preset_json(json: &str) -> serde_json::Result<serde_json::Value> {
    parse_single_json(json)
}
