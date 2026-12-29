use std::sync::Arc;

mod export;
mod several_inputs;

use super::{
    CliProfileSliceRequest, LoadSettingsSliceRequest, load_settings, slice_cli_profile_source,
};
use crate::{
    ConfigOverrides, ConfigSubstitution, GenerationMetadata, InputFormat, LoadSettingsRequest,
    NativeRefreshPresets, PresetCatalogHandle, ProcessedGCode, Project, SliceError, SlicerContext,
    UpwardMachineSource,
    project::{
        LoadedProfileProject, SelectedProfile, SettingsArrange, export_loaded_project_settings,
        export_prepared_settings,
    },
};

/// An input admitted before opening any externally supplied presets.
pub struct CliPresetProject {
    input: Arc<Vec<u8>>,
    loaded: Option<Box<LoadedProfileProject>>,
    arrange: Option<SettingsArrange>,
}

impl CliPresetProject {
    /// Open and parse a 3MF project once, optionally checking its application
    /// version (`bbs_3mf.cpp:1537-1550, 1944-1947`) before reading meshes,
    /// without running the normative `post_process` check yet.
    pub fn open(
        input: impl Into<Arc<Vec<u8>>>,
        allow_newer_file: bool,
        filename: &str,
    ) -> Result<Self, SliceError> {
        let input = input.into();
        if InputFormat::detect(input.as_slice()) == InputFormat::ThreeMf {
            Self::open_3mf(input, allow_newer_file, filename)
        } else {
            Ok(Self {
                input,
                loaded: None,
                arrange: None,
            })
        }
    }

    /// Open a positional 3MF even if its ZIP signature is missing.
    pub fn open_3mf(
        input: impl Into<Arc<Vec<u8>>>,
        allow_newer_file: bool,
        filename: &str,
    ) -> Result<Self, SliceError> {
        let input = input.into();
        let loaded = LoadedProfileProject::open(input.as_slice(), !allow_newer_file, filename)?;
        Ok(Self {
            input,
            loaded: Some(Box::new(loaded)),
            arrange: None,
        })
    }

    /// Import 3MF geometry and check embedded scripts before preset reads
    /// (`OrcaSlicer.cpp:1755–1810,1953–2024`). Other formats are unchanged.
    pub fn admit(
        input: impl Into<Arc<Vec<u8>>>,
        context: &SlicerContext<'_>,
        filename: &str,
    ) -> Result<Self, SliceError> {
        let project = Self::open(input, true, filename)?;
        project.check_post_process(context)?;
        Ok(project)
    }

    /// Run the embedded `post_process` admission gate when enabled by `context`.
    pub fn check_post_process(&self, context: &SlicerContext<'_>) -> Result<(), SliceError> {
        if context.normative_check()
            && let Some(loaded) = self.loaded.as_deref()
        {
            loaded.validate_post_process()?;
        }
        Ok(())
    }

    /// Repair every loaded volume in transform position
    /// (`OrcaSlicer.cpp:5246-5261`). Non-3MF inputs have no loaded
    /// volumes here; the direct STL route repairs its own imports.
    pub fn repair_volumes(&mut self) -> Result<(), SliceError> {
        match self.loaded.as_deref_mut() {
            Some(loaded) => loaded.project_mut().repair_volumes(),
            None => Ok(()),
        }
    }

    pub fn input(&self) -> &[u8] {
        self.input.as_slice()
    }

    pub fn shared_input(&self) -> Arc<Vec<u8>> {
        Arc::clone(&self.input)
    }

    /// The loaded project geometry, when the admitted input is a saved 3MF.
    pub fn project(&self) -> Option<&Project> {
        self.loaded.as_deref().map(LoadedProfileProject::project)
    }

    pub fn project_mut(&mut self) -> Option<&mut Project> {
        self.loaded
            .as_deref_mut()
            .map(LoadedProfileProject::project_mut)
    }

    /// `PartPlate::reload_all_objects` / `load_nozzle_infos_with_compatibility`
    /// (`MultiNozzleUtils.cpp:900-916`): older 3MF plates without `<nozzle>`
    /// tags and without a single nozzle group per filament take the fallback.
    pub fn legacy_nozzle_info_warning(&self) -> bool {
        use std::io::Read;
        if !self.is_bbl_family_3mf() {
            return false;
        }
        let Ok(mut archive) = zip::ZipArchive::new(std::io::Cursor::new(self.input.as_slice()))
        else {
            return false;
        };
        let Ok(mut file) = archive.by_name("Metadata/slice_info.config") else {
            return false;
        };
        let mut bytes = Vec::new();
        if file.read_to_end(&mut bytes).is_err() {
            return false;
        }
        let text = String::from_utf8_lossy(&bytes);
        if text.contains("<nozzle ") {
            return false;
        }
        let mut count = 0usize;
        let mut valid = true;
        for tag in text.split("<filament ").skip(1) {
            count += 1;
            let tag = tag.split('>').next().unwrap_or_default();
            let Some(start) = tag.find("group_id=\"") else {
                valid = false;
                break;
            };
            let rest = &tag[start + 10..];
            let value = &rest[..rest.find('"').unwrap_or(0)];
            if value
                .split(',')
                .filter(|token| !token.trim().is_empty())
                .count()
                != 1
            {
                valid = false;
                break;
            }
        }
        count == 0 || !valid
    }

    /// `OrcaSlicer.cpp:4069-4083`: the flush palette warning selected by the
    /// project palette, matrix presence and nozzle/colour changes.
    pub fn flush_colors_warning(&self, overrides: &ConfigOverrides) -> Option<&'static str> {
        let loaded = self.loaded.as_deref()?;
        let project = loaded.project();
        let raw = &project.documents().project_settings_raw;
        let mut context = crate::options::flush_matrix::PreparationContext::capture(
            raw,
            overrides,
            loaded.is_bbl_family_3mf(),
        )
        .ok()?;
        context.bind_filament_count(project.cli_filament_count());
        crate::options::flush_matrix::palette_warning(project.settings(), raw, &context)
            .ok()
            .flatten()
    }

    /// `OrcaSlicer.cpp:3374`: the CLI defaults `curr_bed_type` only when the
    /// loaded project has neither a printer nor a bed type of its own.
    pub fn bed_default_applies(&self, overrides: &ConfigOverrides) -> bool {
        if overrides.has_override("curr_bed_type") {
            return false;
        }
        let raw = self
            .loaded
            .as_deref()
            .and_then(|loaded| loaded.embedded_raw());
        let printer_empty = raw
            .and_then(|raw| raw.get("printer_settings_id"))
            .and_then(|value| value.token())
            .is_none_or(|name| name.is_empty());
        let no_bed = raw.is_none_or(|raw| !raw.contains_key("curr_bed_type"));
        printer_empty && no_bed
    }

    pub fn apply_cli_transforms(
        &mut self,
        transforms: &[crate::CliSavedProjectTransform],
    ) -> Result<(), SliceError> {
        if let Some(project) = self.project_mut() {
            project.apply_cli_transforms(transforms)?;
        }
        Ok(())
    }

    /// Validate a signed saved-project plate selector (`OrcaSlicer.cpp:5291-5299`):
    /// 0 selects all plates, 1..=plate count selects one plate.
    pub fn cli_plate_count(&self) -> usize {
        self.project()
            .map_or(0, |project| project.cli_plate_count())
    }

    pub fn validate_plate_selection(&self, selection: i32) -> Result<u32, SliceError> {
        let Some(project) = self.project() else {
            return if selection < 0 {
                Err(SliceError::InvalidPlateSelection {
                    selection,
                    total: 0,
                })
            } else {
                Ok(selection as u32)
            };
        };
        project.validate_plate_selection(selection, self.is_bbl_family_3mf())
    }

    /// Scope the loaded model to one saved plate (`bbs_3mf.cpp:2202-2222`).
    pub fn prepare_import_scope(&mut self, plate: u32) {
        if let Some(project) = self.project_mut() {
            project.prepare_import_scope(Some(plate));
        }
    }

    /// `OrcaSlicer.cpp:4229-4240` over the loaded project's original filament count.
    pub fn check_mixed_filament_load(&self) -> Result<(), SliceError> {
        self.loaded
            .as_deref()
            .map_or(Ok(()), LoadedProfileProject::check_mixed_filament_load)
    }

    /// `OrcaSlicer.cpp:1854` `inherits_group` size warning for the loaded project.
    pub fn mixed_load_warning(&self) -> Option<String> {
        self.loaded
            .as_deref()
            .and_then(LoadedProfileProject::mixed_load_warning)
    }

    /// Consume the loaded project for routes that merge it with other models.
    pub fn into_project(self) -> Result<Option<Project>, SliceError> {
        let Some(loaded) = self.loaded else {
            return Ok(None);
        };
        let (project, _) = loaded.into_direct_project(&crate::ConfigOverrides::empty())?;
        Ok(Some(project))
    }

    /// Embedded project-settings substitutions captured during the single 3MF load.
    pub fn substitutions(&self) -> &[ConfigSubstitution] {
        self.loaded
            .as_deref()
            .map_or(&[], LoadedProfileProject::substitutions)
    }

    /// Original BBL machine identity captured during the single 3MF load.
    pub fn upward_source(&self) -> Result<Option<&UpwardMachineSource>, SliceError> {
        match self.loaded.as_deref() {
            Some(loaded) => loaded.upward_source(),
            None => Ok(None),
        }
    }

    /// Moves out the original BBL machine identity captured during the single 3MF load.
    pub fn take_upward_source(&mut self) -> Result<Option<UpwardMachineSource>, SliceError> {
        match self.loaded.as_deref_mut() {
            Some(loaded) => loaded.take_upward_source(),
            None => Ok(None),
        }
    }

    /// Saved printer model and system name for the downward default target list.
    pub fn saved_printer_identity(&self) -> Option<crate::SavedPrinterIdentity> {
        let raw = self.loaded.as_deref()?.embedded_raw()?;
        crate::SavedPrinterIdentity::from_raw_settings(raw).ok()
    }

    /// `OrcaSlicer.cpp:1982-1990`: source-file technology mismatch for a CLI override.
    pub fn printer_technology_mismatch(&self, overrides: &ConfigOverrides) -> Option<u8> {
        let source = self.source_printer_technology()?;
        let cli = cli_printer_technology(overrides)?;
        (cli != source).then_some(cli)
    }

    /// `OrcaSlicer.cpp:1355,1983-1986`: the technology after the input file, as the enum
    /// byte: the CLI override, otherwise the embedded project's.
    pub fn printer_technology(&self, overrides: &ConfigOverrides) -> Option<u8> {
        cli_printer_technology(overrides).or_else(|| self.source_printer_technology())
    }

    fn source_printer_technology(&self) -> Option<u8> {
        let source = self
            .loaded
            .as_deref()?
            .embedded_raw()?
            .get("printer_technology")
            .and_then(|value| value.token())?;
        printer_technology_byte(&source)
    }

    /// Select the original printer's list before replacement. The slice
    /// publishes it only after the compatibility check succeeds.
    pub fn prepare_replacement_upward(
        &mut self,
        input: crate::UpwardMachineInput<'_>,
    ) -> Result<(), SliceError> {
        if let Some(loaded) = self.loaded.as_deref_mut() {
            loaded.replacement_upward = loaded
                .upward_source()?
                .map(|source| source.select(input))
                .transpose()?;
        }
        Ok(())
    }

    /// Whether the imported 3MF producer belongs to the Bambu/Orca family.
    pub fn is_bbl_family_3mf(&self) -> bool {
        self.loaded
            .as_deref()
            .is_some_and(LoadedProfileProject::is_bbl_family_3mf)
    }

    pub fn clear_print_compatible_printers(&mut self) -> Result<(), SliceError> {
        self.apply_uptodate_unmarked((true, false, true))
    }

    pub fn apply_uptodate_compatible_printers(
        &mut self,
        (uptodate, load_settings_supplied): (bool, bool),
    ) -> Result<(), SliceError> {
        self.apply_uptodate_unmarked((uptodate, load_settings_supplied, true))
    }

    /// `OrcaSlicer.cpp:1895,3213,3344-3381,3511-3545,3836-3846,4255`: unmarked
    /// `--uptodate` clears `print_compatible_printers` and resets filament variants.
    pub fn apply_uptodate_unmarked(
        &mut self,
        (uptodate, load_settings, load_filaments): (bool, bool, bool),
    ) -> Result<(), SliceError> {
        if uptodate
            && !self.is_bbl_family_3mf()
            && let Some(loaded) = self.loaded.as_deref_mut()
        {
            loaded.apply_unmarked_uptodate_fields(!load_settings, !load_filaments)?;
        }
        Ok(())
    }

    /// Number of saved filament slots, or `None` for a non-BBL input.
    pub fn bbl_embedded_filament_count(&self) -> Option<usize> {
        self.loaded
            .as_deref()
            .filter(|loaded| loaded.is_bbl_family_3mf())
            .map(|loaded| loaded.project().cli_filament_count())
    }

    pub(crate) fn into_parts(self) -> (Arc<Vec<u8>>, Option<Box<LoadedProfileProject>>) {
        (self.input, self.loaded)
    }

    pub fn slice_with_profiles(
        self,
        request: CliProfileSliceRequest<'_>,
        metadata: GenerationMetadata,
        context: SlicerContext<'_>,
    ) -> Result<ProcessedGCode, SliceError> {
        let (input, loaded) = self.into_parts();
        slice_cli_profile_source((input.as_slice(), loaded), request, metadata, context)
    }

    pub fn slice_with_load_settings(
        self,
        request: LoadSettingsSliceRequest<'_>,
        refresh: Option<&NativeRefreshPresets>,
        metadata: GenerationMetadata,
        context: SlicerContext<'_>,
    ) -> Result<Vec<u8>, SliceError> {
        let (input, loaded) = self.into_parts();
        load_settings::slice_load_settings_source(
            (input.as_slice(), loaded),
            request,
            refresh,
            (metadata, false),
            context,
        )
        .map(|processed| processed.gcode)
    }

    /// Plain model inputs have neither a saved configuration nor plate records.
    pub fn is_plain_3mf(&self) -> bool {
        self.loaded.as_deref().is_some_and(|loaded| {
            !loaded.is_bbl_family_3mf()
                && loaded.embedded_raw().is_none()
                && loaded.project().plates().is_empty()
        })
    }

    /// Plain 3MF inputs without saved configuration or plate records, including
    /// Bambu/Orca-tagged archives without `Metadata/model_settings.config`.
    pub fn is_plain_model_3mf(&self) -> bool {
        self.loaded.as_deref().is_some_and(|loaded| {
            loaded.embedded_raw().is_none() && loaded.project().plates().is_empty()
        })
    }

    pub fn slice_with_load_settings_processed(
        self,
        request: LoadSettingsSliceRequest<'_>,
        refresh: Option<&NativeRefreshPresets>,
        generation: (GenerationMetadata, bool),
        context: SlicerContext<'_>,
    ) -> Result<ProcessedGCode, SliceError> {
        let (input, loaded) = self.into_parts();
        load_settings::slice_load_settings_source(
            (input.as_slice(), loaded),
            request,
            refresh,
            generation,
            context,
        )
    }
}

/// `OrcaSlicer.cpp:1355`: the `--printer-technology` value as the enum byte.
pub fn cli_printer_technology(overrides: &ConfigOverrides) -> Option<u8> {
    printer_technology_byte(overrides.tokens("printer_technology")?.last()?)
}

/// `PrinterTechnology` (`Config.hpp:228-237`) as its `unsigned char` value.
pub fn printer_technology_byte(token: &str) -> Option<u8> {
    match token {
        "FFF" => Some(0),
        "SLA" => Some(1),
        _ => None,
    }
}
