use super::super::saved_assets::PlateImages;
use crate::{
    CliArrangeMode, CliSavedProjectTransform, ConfigOverrides, LoadSettingsFile,
    LoadedPresetSources, PresetCatalogHandle,
};

/// Saved plate previews and auxiliary members retained by an assemble export.
#[derive(Default)]
pub struct AssembleArchiveAssets {
    pub(super) previews: Option<PlateImages>,
    pub(super) auxiliary: Vec<(String, Vec<u8>)>,
}

/// Options for packaging an already-prepared assembled or list `Project` to 3MF.
pub struct AssembleExportRequest<'a> {
    pub selection: Option<i32>,
    pub single_3mf_input: bool,
    pub arranged: bool,
    pub is_list: bool,
    pub saved_project: bool,
    pub mixed_saved_project: bool,
    pub min_save: bool,
    pub uptodate: bool,
    pub catalog: Option<&'a PresetCatalogHandle>,
    pub model_metadata: &'a [(String, String)],
    pub overrides: &'a ConfigOverrides,
    pub archive_assets: Option<AssembleArchiveAssets>,
}

/// Inputs for CLI `--assemble --export-3mf` (`OrcaSlicer.cpp:4911-4936,7340-7405`).
pub struct CliAssembleExportRequest<'a> {
    pub inputs: &'a [(&'a [u8], &'a str)],
    pub loaded_sources: Option<&'a LoadedPresetSources>,
    pub preset_settings: &'a [LoadSettingsFile<'a>],
    pub preset_filaments: &'a [LoadSettingsFile<'a>],
    pub catalog: Option<&'a PresetCatalogHandle>,
    pub refresh: Option<&'a crate::NativeRefreshPresets>,
    pub overrides: &'a ConfigOverrides,
    pub transforms: &'a [CliSavedProjectTransform],
    pub arrange: CliArrangeMode,
    pub allow_rotations: bool,
    pub align_to_y_axis: Option<bool>,
    pub orient: bool,
    pub ensure_on_bed: bool,
    pub repair: bool,
    pub selection: Option<i32>,
    pub min_save: bool,
    pub uptodate: bool,
    pub model_metadata: &'a [(String, String)],
    pub load_filament_ids: &'a [i32],
}
