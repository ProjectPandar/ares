use std::sync::Arc;

mod export;

use super::{
    CliProfileSliceRequest, LoadSettingsSliceRequest, load_settings, slice_cli_profile_source,
};
use crate::{
    ConfigOverrides, ConfigSubstitution, GenerationMetadata, InputFormat, LoadSettingsRequest,
    NativeRefreshPresets, PresetCatalogHandle, ProcessedGCode, Project, SliceError, SlicerContext,
    UpwardMachineSource,
    project::{
        LoadedProfileProject, SelectedProfile, export_loaded_project_settings,
        export_prepared_settings,
    },
};

/// An input admitted before opening any externally supplied presets.
pub struct CliPresetProject {
    input: Arc<Vec<u8>>,
    loaded: Option<Box<LoadedProfileProject>>,
}

impl CliPresetProject {
    /// Open and parse a 3MF project once, optionally checking its application
    /// version (`bbs_3mf.cpp:1537-1550, 1944-1947`) before reading meshes,
    /// without running the normative `post_process` check yet.
    pub fn open(
        input: impl Into<Arc<Vec<u8>>>,
        allow_newer_file: bool,
    ) -> Result<Self, SliceError> {
        let input = input.into();
        if InputFormat::detect(input.as_slice()) == InputFormat::ThreeMf {
            Self::open_3mf(input, allow_newer_file)
        } else {
            Ok(Self {
                input,
                loaded: None,
            })
        }
    }

    /// Open a positional 3MF even if its ZIP signature is missing.
    pub fn open_3mf(
        input: impl Into<Arc<Vec<u8>>>,
        allow_newer_file: bool,
    ) -> Result<Self, SliceError> {
        Self::open_3mf_named(input, allow_newer_file, "")
    }

    pub fn open_3mf_named(
        input: impl Into<Arc<Vec<u8>>>,
        allow_newer_file: bool,
        filename: &str,
    ) -> Result<Self, SliceError> {
        let input = input.into();
        let loaded =
            LoadedProfileProject::open_named(input.as_slice(), !allow_newer_file, filename)?;
        Ok(Self {
            input,
            loaded: Some(Box::new(loaded)),
        })
    }

    pub fn open_named(
        input: impl Into<Arc<Vec<u8>>>,
        allow_newer_file: bool,
        filename: &str,
    ) -> Result<Self, SliceError> {
        let input = input.into();
        if InputFormat::detect(input.as_slice()) == InputFormat::ThreeMf {
            return Self::open_3mf_named(input, allow_newer_file, filename);
        }
        Ok(Self {
            input,
            loaded: None,
        })
    }

    /// Import 3MF geometry and check embedded scripts before preset reads
    /// (`OrcaSlicer.cpp:1755–1810,1953–2024`). Other formats are unchanged.
    pub fn admit(
        input: impl Into<Arc<Vec<u8>>>,
        context: &SlicerContext<'_>,
    ) -> Result<Self, SliceError> {
        let project = Self::open(input, true)?;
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

    /// Validate a signed saved-project plate selector (`OrcaSlicer.cpp:5291-5299`):
    /// 0 selects all plates, 1..=plate count selects one plate.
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
        if let Some(loaded) = self.loaded.as_deref_mut() {
            loaded.clear_print_compatible_printers()?;
        }
        Ok(())
    }

    /// `OrcaSlicer.cpp:1895,3213,3344-3381`: unmarked `--uptodate` clears the
    /// captured compatibility list when no machine/process file is supplied.
    pub fn apply_uptodate_compatible_printers(
        &mut self,
        (uptodate, load_settings_supplied): (bool, bool),
    ) -> Result<(), SliceError> {
        if uptodate && !load_settings_supplied && !self.is_bbl_family_3mf() {
            self.clear_print_compatible_printers()?;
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

    /// Capture the placed model and the same print as the loose G-code
    /// for OrcaSlicer.cpp:7182–7193,7340–7345.
    pub fn slice_plain_3mf_for_export(
        self,
        request: LoadSettingsSliceRequest<'_>,
        context: SlicerContext<'_>,
    ) -> Result<ProcessedGCode, SliceError> {
        use crate::project_slice::{
            ArchiveSource, ProjectInput, ProjectSource, slice_source_with_archive,
        };
        let (input_bytes, loaded) = self.into_parts();
        let bytes = input_bytes.as_slice();
        let input = ProjectInput::ReplacementCliBytes {
            bytes,
            arrange: context.cli_arrange,
            allow_rotations: context.cli_arrange_rotations,
            align_to_y_axis: context.cli_align_to_y_axis,
            plain_load: true,
            transforms: context.cli_saved_transforms(),
            skip_objects: context.cli_skip_objects,
            repetitions: context.cli_repetitions,
        };
        let is_bbl = loaded
            .as_deref()
            .is_some_and(LoadedProfileProject::is_bbl_family_3mf);
        let arranged = match context.cli_arrange {
            crate::CliArrangeMode::Disable => false,
            crate::CliArrangeMode::Force => true,
            crate::CliArrangeMode::Auto => !is_bbl,
        };
        let mut processed = load_settings::with_load_settings_source(
            (input, bytes, None),
            request,
            None,
            false,
            |source| {
                slice_source_with_archive(
                    ProjectSource { loaded, ..source },
                    GenerationMetadata::default(),
                    false,
                    context,
                    Some(ArchiveSource::PlainThreeMf),
                )
            },
        )?;
        if !arranged && let Some(archive) = processed.archive.as_mut() {
            archive.plate_instances.clear();
        }
        Ok(processed)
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
