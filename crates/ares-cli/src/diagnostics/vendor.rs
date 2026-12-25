use std::{fs, path::Path};

use ares_core::{
    LoadSettingsFile, LoadedPresetSources, NativeRefreshPresets, PresetCatalogHandle,
    PresetVendorMiss, ProjectPresetLookup, UpwardMachineSource,
};

use super::DiagnosticLog;

impl DiagnosticLog {
    pub(crate) fn plate_vendors(
        &mut self,
        source: Option<&UpwardMachineSource>,
        settings: &ares_core::CliPlatesSettings<'_>,
        resources: Option<&Path>,
    ) {
        use ares_core::CliPlatesSettings;
        match settings {
            CliPlatesSettings::Files {
                settings,
                filaments,
                loaded_sources,
                retained_refresh,
                ..
            } => self.project_vendors(
                source,
                (settings, filaments, *loaded_sources),
                (*retained_refresh, None),
                resources,
            ),
            CliPlatesSettings::RetainedRefresh(refresh) => {
                self.project_vendors(source, (&[], &[], None), (Some(refresh), None), resources);
                self.variant_misses(Some(refresh));
            }
            CliPlatesSettings::Embedded { system_catalog } => {
                self.project_vendors(source, (&[], &[], None), (None, *system_catalog), resources)
            }
            CliPlatesSettings::Catalog { .. } => (),
        }
    }

    pub(crate) fn variant_misses(&mut self, refresh: Option<&NativeRefreshPresets>) {
        let Some(refresh) = refresh else {
            return;
        };
        let (machine, process) = refresh.missing_variant_config();
        self.uptodate_missing_variants(machine, process);
    }

    /// `OrcaSlicer.cpp:3062,3212-3243,3390-3395`: `compute_variant_index` logs
    /// missing extruder variant options under `--uptodate`.
    pub(crate) fn uptodate_missing_variants(&mut self, machine: bool, process: bool) {
        if machine {
            self.error(format_args!(
                "operator():3062, can not get printer_extruder_variant or printer_extruder_id from new config"
            ));
        }
        if process {
            self.error(format_args!(
                "operator():3062, can not get print_extruder_variant or print_extruder_id from new config"
            ));
        }
    }

    pub(crate) fn project_vendors(
        &mut self,
        source: Option<&UpwardMachineSource>,
        files: (
            &[LoadSettingsFile<'_>],
            &[LoadSettingsFile<'_>],
            Option<&LoadedPresetSources>,
        ),
        (refresh, catalog): (Option<&NativeRefreshPresets>, Option<&PresetCatalogHandle>),
        resources: Option<&Path>,
    ) {
        let Some(source) = source.filter(|_| self.debug != 0) else {
            return;
        };
        for _ in 0..source.hybrid_head_count() {
            self.hybrid_nozzle();
        }
        let Ok(resources) = crate::installed_resources::resolve(resources) else {
            return;
        };
        let Ok(entries) = fs::read_dir(resources.join("profiles")) else {
            return;
        };
        let mut paths = Vec::new();
        for entry in entries {
            let Ok(entry) = entry else { return };
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "json") {
                paths.push(path);
            }
        }
        paths.sort();
        source.visit_project_presets(
            files,
            refresh,
            paths.into_iter().map(|path| fs::read(path).ok()),
            |lookup| match lookup {
                ProjectPresetLookup::VendorMiss(miss) => self.vendor_miss(miss),
                ProjectPresetLookup::ListedPrinter => {
                    let catalog = catalog.or_else(|| refresh?.system_catalog.as_ref());
                    self.printer_variants(source, catalog, &resources);
                }
            },
        );
    }

    fn printer_variants(
        &mut self,
        source: &UpwardMachineSource,
        catalog: Option<&PresetCatalogHandle>,
        resources: &Path,
    ) {
        // Some replacement paths don't need a catalog to apply their overlays.
        let loaded;
        let catalog = match catalog {
            Some(catalog) => catalog,
            None => {
                let Ok(system) = crate::project_presets::load_resources_catalog(resources) else {
                    return;
                };
                loaded = system;
                &loaded
            }
        };
        if let Some((variants, ids)) = source.printer_variant_mismatch(catalog) {
            self.error(format_args!(
                "update_non_diff_values_to_base_config size of printer_extruder_variant = {variants}, not equal to size of printer_extruder_id = {ids}"
            ));
        }
    }

    fn vendor_miss(&mut self, miss: PresetVendorMiss<'_>) {
        let name = miss.name();
        self.error(format_args!(
            "find_preset_vendor Could not find vendor for preset {name}"
        ));
        match miss {
            PresetVendorMiss::Filament { slot, .. } => self.warning(format_args!(
                "CLI: system filament preset '{name}' not resolved (No vendor lists the preset); filament {slot} keeps its values"
            )),
            _ => self.warning(format_args!(
                "CLI: system preset '{name}' not resolved (No vendor lists the preset); the project keeps its values"
            )),
        }
    }
}
