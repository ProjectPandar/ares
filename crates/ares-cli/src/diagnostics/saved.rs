use std::path::Path;

use ares_core::{
    CliPresetProject, ConfigOverrides, LoadSettingsFile, LoadedPresetSources, Project,
    SavedProjectDiagnostic, UpwardMachineSource,
};

use super::DiagnosticLog;

impl DiagnosticLog {
    pub(crate) fn saved_project_load_done(&mut self, load_slicedata: bool) {
        if load_slicedata {
            self.log_pending_load_slicedata_shrink();
        }
    }

    pub(crate) fn log_pending_load_slicedata_shrink(&mut self) {
        if self.saved_load_bed_reduced && !self.load_slicedata_shrink_logged {
            self.load_slicedata_shrink_logged = true;
            self.warning(format_args!("use load_slicedata when shrink_to_new_bed."));
        }
    }

    pub(crate) fn saved_project_load_diagnostics(
        &mut self,
        project: &CliPresetProject,
        overrides: &ConfigOverrides,
    ) {
        for event in project.saved_project_load_diagnostics(overrides) {
            self.saved_project_diagnostic(event);
        }
    }

    pub(crate) fn saved_project_diagnostic(&mut self, event: SavedProjectDiagnostic) {
        match event {
            SavedProjectDiagnostic::LoadGroupDone => (),
            SavedProjectDiagnostic::SpiralDuplicateSkipped => {
                self.warning(format_args!(
                    "Spiral mode can not be duplicated under by-object print, skip duplicate"
                ));
            }
            SavedProjectDiagnostic::WipeTowerPositionReuse { plate, x, y } => {
                self.warning(format_args!(
                    "plate {plate}: wipe_tower_x/y only has {x}/{y} entries, reusing entry 0's position"
                ));
            }
            SavedProjectDiagnostic::PrinterVariantOptionMissing { key } => {
                self.warning(format_args!(
                    "update_values_to_printer_extruders_for_multiple_filaments, Line 11909: option {key} not found or empty, skipping"
                ));
            }
            SavedProjectDiagnostic::PrinterVariantOptionOutOfRange { key, slot } => {
                self.warning(format_args!(
                    "update_values_to_printer_extruders_for_multiple_filaments, Line 11916: option {key} slot index {slot} out of range, keeping first value"
                ));
            }
            SavedProjectDiagnostic::WipeTowerMoved {
                plate,
                x,
                y,
                overlaps_objects,
            } => {
                let reason = if overlaps_objects {
                    "onto an object, as no free space is left"
                } else {
                    "to free space"
                };
                self.warning(format_args!(
                    "plate {plate}: the wipe tower no longer fits at its saved position {{{x}, {y}}} and was moved {reason}"
                ));
            }
            SavedProjectDiagnostic::FilamentSelfIndexRegenerated {
                min,
                max,
                count,
                size,
            } => {
                self.warning(format_args!(
                    "filament_self_index range [{min}, {max}] (size {size}) is invalid for filament_count {count}, regenerating"
                ));
            }
            SavedProjectDiagnostic::LoadSlicedataShrink => {
                self.warning(format_args!("use load_slicedata when shrink_to_new_bed."));
            }
            SavedProjectDiagnostic::NoFilamentColors => {
                self.warning(format_args!("no filament colors found in projects"));
            }
            SavedProjectDiagnostic::FilamentColorsCountZero => {
                self.warning(format_args!("filament colors count is 0 in projects"));
            }
            SavedProjectDiagnostic::OnlyOneFilamentColour { count } => {
                self.warning(format_args!(
                    "only {count} filament colour,  finally set disable_wipe_tower_after_mapping to true"
                ));
            }
            SavedProjectDiagnostic::DisableWipeTowerSmoothTimelapse => {
                self.warning(format_args!(
                    "4372: disable_wipe_tower_after_mapping: set back to false due to smooth timelapse!"
                ));
            }
            SavedProjectDiagnostic::DisableWipeTowerSingleMappedFilament => {
                self.warning(format_args!(
                    "4377: disable_wipe_tower_after_mapping: disable prime tower for only one filament!"
                ));
            }
            SavedProjectDiagnostic::BedReduction { old, new } => {
                self.saved_load_bed_reduced = true;
                self.bed_reduction(old, new);
            }
            SavedProjectDiagnostic::SkipModifiedGCode { plate, extra } => {
                self.warning(format_args!(
                    "skip_modified_gcodes: remove custom gcodes {extra} in plate {plate}"
                ));
            }
            SavedProjectDiagnostic::NozzleInfoFallback => {
                self.warning(format_args!(
                    "load_nozzle_infos_with_compatibility: building nozzle list from filament map and volume types"
                ));
            }
            SavedProjectDiagnostic::ArrangeDropWipeTower => {
                self.warning(format_args!(
                    "runarrange: not a multi-color object anymore, drop the wipe tower before arrange."
                ));
            }
            SavedProjectDiagnostic::ArrangeCannotFit => {
                self.warning(format_args!(
                    "postprocess_bed_index_for_selected: can not be arranged inside plate!"
                ));
            }
            SavedProjectDiagnostic::NozzleGroupBuildFailed => {
                self.error(format_args!(
                    "Failed to build nozzle group result from filament nozzle map!"
                ));
            }
            SavedProjectDiagnostic::MissingNozzleGroup {
                filament,
                layer,
                line,
            } => {
                self.error(format_args!(
                    "get_config_index, Line {line}: could not found group_nozzle_info corresponding to filament_id {filament}, layer_id {layer} (further occurrences for this filament suppressed)"
                ));
            }
        }
    }

    pub(crate) fn saved_resource_misses(
        &mut self,
        source: &UpwardMachineSource,
        resources: Option<&Path>,
        (uptodate, explicit_machine, explicit_process, explicit_filaments): (
            bool,
            bool,
            bool,
            bool,
        ),
    ) {
        let Ok(resources) = crate::installed_resources::resolve(resources) else {
            return;
        };
        let missing = |kind: &str, name: &str| {
            !resources
                .join("profiles")
                .join("BBL")
                .join(kind)
                .join(format!("{name}.json"))
                .exists()
        };
        let printer = source.system_printer();
        let process = source.system_process();
        let machine_miss = |log: &mut Self, line: usize| {
            if !printer.is_empty() && missing("machine_full", printer) {
                log.warning(format_args!(
                    "run:{line}, can not find system preset file: {} ",
                    resources
                        .join("profiles/BBL/machine_full")
                        .join(format!("{printer}.json"))
                        .display()
                ));
            }
        };
        let process_miss = |log: &mut Self, line: usize| {
            if !process.is_empty() && missing("process_full", process) {
                log.warning(format_args!(
                    "run:{line}, can not find system preset file: {} ",
                    resources
                        .join("profiles/BBL/process_full")
                        .join(format!("{process}.json"))
                        .display()
                ));
            }
        };
        if uptodate && !explicit_machine {
            machine_miss(self, 2669);
        }
        if uptodate && !explicit_process {
            process_miss(self, 2710);
        }
        if uptodate && !explicit_filaments {
            self.filament_resource_misses(source, &resources);
        }
        if !uptodate || explicit_machine {
            machine_miss(self, 2864);
        }
        if !uptodate || explicit_process {
            process_miss(self, 2888);
        }
    }

    fn filament_resource_misses(&mut self, source: &UpwardMachineSource, resources: &Path) {
        for filament in source.system_filaments() {
            let path = resources
                .join("profiles/BBL/filament_full")
                .join(format!("{filament}.json"));
            if !path.exists() {
                self.warning(format_args!(
                    "run:2781, can not find system preset file: {} ",
                    path.display()
                ));
            }
        }
    }
    pub(crate) fn log_cli_palette_diagnostics(
        &mut self,
        input: CliPaletteDiagnostics<'_, '_>,
        overrides: &ConfigOverrides,
    ) -> Result<(), crate::failure::CliFailure> {
        let palette = Project::cli_palette_diagnostics_for_settings(
            input.settings,
            input.filaments,
            input.loaded_sources,
            overrides,
        )
        .map_err(|error| {
            crate::failure::slice_error_to_failure(
                error,
                input.report,
                #[cfg(target_os = "linux")]
                0,
            )
        })?;
        self.saved_project_diagnostics(palette);
        Ok(())
    }

    pub(crate) fn saved_project_diagnostics(
        &mut self,
        events: Vec<ares_core::SavedProjectDiagnostic>,
    ) {
        for event in events {
            self.saved_project_diagnostic(event);
        }
    }
}

/// Inputs for logging palette diagnostics from CLI settings and filaments.
pub(crate) struct CliPaletteDiagnostics<'a, 'b> {
    pub(crate) settings: &'a [LoadSettingsFile<'b>],
    pub(crate) filaments: &'a [LoadSettingsFile<'b>],
    pub(crate) loaded_sources: Option<&'a LoadedPresetSources>,
    pub(crate) report: &'a Path,
}
