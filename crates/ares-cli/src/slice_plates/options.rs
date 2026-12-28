use std::{cell::RefCell, io, path::Path};

use crate::{
    SliceArgs,
    args::ProjectActionArgs,
    diagnostics::DiagnosticLog,
    failure::CliFailure,
    native_refresh,
    preset_sources::{PresetReadContext, ReadPresetFile, read_filament_files, read_setting_files},
};

pub(crate) fn output_directory(args: &SliceArgs) -> Option<&Path> {
    args.outputdir
        .as_deref()
        .filter(|path| !path.as_os_str().is_empty())
}

pub(crate) fn model_filename(input: &Path) -> Result<&str, CliFailure> {
    input
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid model filename").into())
}

pub(crate) struct PlateOptions<'a> {
    pub input: &'a Path,
    pub directory: Option<&'a Path>,
    pub actions: &'a ProjectActionArgs,
    pub datadir: Option<&'a Path>,
    pub load_settings: Option<Vec<&'a str>>,
    pub load_filaments: Option<Vec<&'a str>>,
    pub project_preset_catalog: Option<&'a Path>,
    pub resources_dir: Option<&'a Path>,
    pub uptodate: bool,
    pub uptodate_settings: Option<&'a str>,
    pub uptodate_filaments: Option<&'a str>,
    pub replacement_refresh_settings: Option<&'a str>,
    pub orient: bool,
    pub repair: bool,
    pub allow_newer_file: bool,
    pub no_check: bool,
    pub strict: bool,
    pub export_statistics: bool,
    pub time_limit: i32,
    pub export_slicedata: Option<&'a Path>,
    pub load_slicedata: Option<&'a Path>,
    pub diagnostics: Option<&'a mut DiagnosticLog>,
    #[cfg(target_os = "linux")]
    pub report_plate: u32,
}

impl PlateOptions<'_> {
    /// Reads `--load-settings` then `--load-filaments` (`OrcaSlicer.cpp:2280-2287,2420-2443`).
    pub(super) fn read(
        &mut self,
        report: &Path,
        mut technology: Option<u8>,
        warnings: Option<&mut crate::PositionalWarnings>,
    ) -> Result<
        (
            Vec<ReadPresetFile>,
            Vec<ReadPresetFile>,
            ares_core::LoadedPresetSources,
        ),
        CliFailure,
    > {
        let settings = self.load_settings.as_deref().unwrap_or_default();
        let filaments = self.load_filaments.as_deref().unwrap_or_default();
        let mut ctx = PresetReadContext::new(
            self.datadir,
            report,
            self.diagnostics.as_deref_mut(),
            warnings,
        );
        #[cfg(target_os = "linux")]
        {
            ctx = ctx.with_plate(self.report_plate);
        }
        let settings = read_setting_files(settings, &mut ctx)?;
        let filaments = read_filament_files(filaments, &mut technology, &mut ctx)?;
        Ok((settings, filaments, ctx.into_sources()))
    }
}

impl<'a> From<&'a SliceArgs> for PlateOptions<'a> {
    fn from(args: &'a SliceArgs) -> Self {
        Self {
            input: args.input(),
            directory: output_directory(args),
            actions: &args.project_actions,
            datadir: args.datadir.as_deref(),
            load_settings: args.load_settings.as_deref().map(crate::split_native_list),
            load_filaments: args.load_filaments.as_deref().map(crate::split_native_list),
            project_preset_catalog: args.project_preset_catalog.as_deref(),
            resources_dir: args.resources_dir.as_deref(),
            uptodate: args.uptodate,
            uptodate_settings: args.uptodate_settings.as_deref(),
            uptodate_filaments: args.uptodate_filaments.as_deref(),
            replacement_refresh_settings: None,
            orient: args.orient == Some(1),
            repair: false,
            allow_newer_file: args.allow_newer_file,
            no_check: false,
            strict: false,
            export_statistics: false,
            time_limit: 0,
            export_slicedata: args.slice_export_slicedata(),
            load_slicedata: args.slice_load_slicedata(),
            diagnostics: None,
            #[cfg(target_os = "linux")]
            report_plate: args.plate.unwrap_or(1),
        }
    }
}

pub(super) struct SliceLog<'a, 'd> {
    pub(super) diagnostics: &'a RefCell<Option<&'d mut DiagnosticLog>>,
    pub(super) pipe: &'a crate::progress_pipe::ProgressPipe,
    pub(super) directory: Option<&'a Path>,
    pub(super) load_slicedata: bool,
}

impl SliceLog<'_, '_> {
    pub(super) fn validation_warning(&self) -> impl FnMut(&ares_core::ValidationWarning) + '_ {
        move |warning| {
            let warning = &warning.message;
            self.pipe.collect_selected_advisory(warning);
            if let Some(log) = self.diagnostics.borrow_mut().as_deref_mut() {
                log.warning(format_args!("got warnings: {warning}"));
            }
        }
    }

    pub(super) fn bed_reduction(&self) -> impl Fn([i32; 3], [i32; 3]) + '_ {
        move |old, new| {
            if let Some(log) = self.diagnostics.borrow_mut().as_deref_mut() {
                log.bed_reduction(old, new);
            }
        }
    }

    pub(super) fn gcode_diagnostic(&self) -> impl Fn(ares_core::GCodeDiagnostic<'_>) + '_ {
        move |event| {
            if let Some(log) = self.diagnostics.borrow_mut().as_deref_mut() {
                log.gcode_diagnostic(self.directory, event);
            }
        }
    }

    pub(super) fn slicedata_fallback(&self) -> impl Fn(ares_core::SliceDataFallback) + '_ {
        move |event| {
            if let Some(log) = self.diagnostics.borrow_mut().as_deref_mut() {
                log.slicedata_load_fallback(event);
            }
        }
    }

    pub(super) fn saved_project_diagnostic(
        &self,
    ) -> impl Fn(ares_core::SavedProjectDiagnostic) + '_ {
        move |event| self.log_saved(event)
    }

    fn log_saved(&self, event: ares_core::SavedProjectDiagnostic) {
        let mut diagnostics = self.diagnostics.borrow_mut();
        let Some(log) = diagnostics.as_deref_mut() else {
            return;
        };
        match event {
            ares_core::SavedProjectDiagnostic::LoadGroupDone => {
                log.saved_project_load_done(self.load_slicedata);
            }
            event => log.saved_project_diagnostic(event),
        }
    }
}
pub(super) fn load_retained_refresh(
    args: &mut PlateOptions<'_>,
    source: &ares_core::UpwardMachineSource,
    result_path: &Path,
) -> Result<ares_core::NativeRefreshPresets, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = result_path;
    native_refresh::load_for_project(
        native_refresh::RefreshInputs {
            datadir: args.datadir,
            resources_dir: args.resources_dir,
            settings: args.uptodate_settings,
            filaments: args.uptodate_filaments,
            #[cfg(target_os = "linux")]
            output: result_path,
        },
        source,
        args.diagnostics.as_deref_mut(),
    )
}
