use std::{fs, path::Path};

use ares_core::{LoadSettingsFile, NativeRefreshPresets, PresetVendorMiss, UpwardMachineSource};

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
                retained_refresh,
                ..
            } => self.project_vendors(source, (settings, filaments), *retained_refresh, resources),
            CliPlatesSettings::RetainedRefresh(refresh) => {
                self.project_vendors(source, (&[], &[]), Some(refresh), resources)
            }
            CliPlatesSettings::Embedded { .. } => {
                self.project_vendors(source, (&[], &[]), None, resources)
            }
            CliPlatesSettings::Catalog { .. } => (),
        }
    }

    pub(crate) fn project_vendors(
        &mut self,
        source: Option<&UpwardMachineSource>,
        files: (&[LoadSettingsFile<'_>], &[LoadSettingsFile<'_>]),
        refresh: Option<&NativeRefreshPresets>,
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
        source.report_vendor_misses(
            files,
            refresh,
            paths.into_iter().map(|path| fs::read(path).ok()),
            |miss| self.vendor_miss(miss),
        );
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
