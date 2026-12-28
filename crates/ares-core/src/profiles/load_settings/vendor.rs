use serde_json::Value;

use super::{LoadSettingsFile, LoadedPresetSources, parse_file, preset_names};
use crate::{
    NativeRefreshPresets, UpwardMachineSource,
    profiles::project_selection::filament_name_conversion,
    project_slice::compatibility::process_fits_printer,
};

/// A resource vendor search exhausted during saved project refresh, before any
/// preset collection or rename lookup (PresetBundle.cpp:403–481,724–751).
#[derive(Clone, Copy, Debug)]
pub enum PresetVendorMiss<'a> {
    Filament { slot: usize, name: &'a str },
    Machine(&'a str),
    Process(&'a str),
}

impl<'a> PresetVendorMiss<'a> {
    pub fn name(self) -> &'a str {
        match self {
            Self::Filament { name, .. } | Self::Machine(name) | Self::Process(name) => name,
        }
    }

    fn listed_in(self, manifest: &Value) -> bool {
        let key = match self {
            Self::Filament { .. } => "filament_list",
            Self::Machine(_) => "machine_list",
            Self::Process(_) => "process_list",
        };
        manifest
            .get(key)
            .and_then(Value::as_array)
            .is_some_and(|list| {
                list.iter()
                    .any(|row| row.get("name").and_then(Value::as_str) == Some(self.name()))
            })
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ProjectPresetLookup<'a> {
    VendorMiss(PresetVendorMiss<'a>),
    ListedPrinter,
}

impl UpwardMachineSource {
    /// Visit retained CLI lookups in Native order. Each manifest is read once
    /// for all pending slots. An unreadable index interrupts discovery.
    pub fn visit_project_presets<'a>(
        &'a self,
        (settings, filaments, sources): (
            &[LoadSettingsFile<'_>],
            &[LoadSettingsFile<'_>],
            Option<&LoadedPresetSources>,
        ),
        refresh: Option<&NativeRefreshPresets>,
        manifests: impl IntoIterator<Item = Option<Vec<u8>>>,
        mut visit: impl FnMut(ProjectPresetLookup<'a>),
    ) {
        let mut machine = false;
        let mut process = false;
        for file in settings {
            let Ok((kind, document)) = parse_file(file, sources) else {
                return;
            };
            match kind.as_str() {
                "machine" if !machine => machine = !document.name.is_empty(),
                "process" if !process => process = !document.name.is_empty(),
                _ => return,
            }
        }
        // OrcaSlicer.cpp:2793–2817. Preserve duplicate names and slot numbers
        // before any filament overlay, even with no dirty settings.
        let mut pending = Vec::new();
        if !machine {
            self.retained_filaments(filaments, refresh, &mut pending);
        }
        // OrcaSlicer.cpp:3000–3004,3167–3200: a rejected project stops
        // after the filament lookups and before printer/process discovery.
        let compatible = machine || process || self.process_compatible;
        let retained_printer = compatible
            && !machine
            && !self.system_printer().is_empty()
            && refresh.is_none_or(|r| r.machine.is_none());
        if retained_printer {
            pending.push(PresetVendorMiss::Machine(self.system_printer()));
        }
        if compatible
            && !process
            && !self.system_process().is_empty()
            && refresh.is_none_or(|r| r.process.is_none())
        {
            pending.push(PresetVendorMiss::Process(self.system_process()));
        }
        let mut manifests = manifests.into_iter();
        while !pending.is_empty() {
            let Some(bytes) = manifests.next() else { break };
            let Some(bytes) = bytes else { return };
            let Ok(manifest) = serde_json::from_slice(crate::profiles::without_utf8_bom(&bytes))
            else {
                return;
            };
            pending.retain(|lookup| !lookup.listed_in(&manifest));
        }
        // OrcaSlicer.cpp:3197–3200 resolves the retained printer before the process.
        let process = pending.pop_if(|miss| matches!(miss, PresetVendorMiss::Process(_)));
        let listed =
            retained_printer && !matches!(pending.last(), Some(PresetVendorMiss::Machine(_)));
        for miss in pending {
            visit(ProjectPresetLookup::VendorMiss(miss));
        }
        if listed {
            visit(ProjectPresetLookup::ListedPrinter);
        }
        if let Some(miss) = process {
            visit(ProjectPresetLookup::VendorMiss(miss));
        }
    }

    /// Whether the process fits the printer the project keeps (`OrcaSlicer.cpp:2922-3004`).
    pub fn keeps_compatible_process(
        &self,
        settings: &[LoadSettingsFile<'_>],
        sources: Option<&LoadedPresetSources>,
    ) -> bool {
        let mut compatible = self.process_compatible;
        for file in settings {
            match parse_file(file, sources) {
                Ok((kind, document)) if kind == "process" => {
                    compatible = process_fits_printer(
                        &preset_names::descriptor(&document),
                        &self.settings,
                        self.system_printer(),
                    )
                    .unwrap_or(true);
                }
                _ => return true,
            }
        }
        compatible
    }

    fn retained_filaments<'a>(
        &'a self,
        filaments: &[LoadSettingsFile<'_>],
        refresh: Option<&NativeRefreshPresets>,
        pending: &mut Vec<PresetVendorMiss<'a>>,
    ) {
        for (index, name) in self.system_filaments().iter().enumerate() {
            if name.is_empty()
                || filaments
                    .get(index)
                    .is_some_and(|file| !file.label.is_empty())
                || refresh.is_some_and(|r| {
                    r.filaments.get(index).is_some_and(Option::is_some)
                        || r.replaced_filaments.get(index) == Some(&true)
                })
            {
                continue;
            }
            let name = filament_name_conversion(&self.printer_id, name).unwrap_or(name);
            pending.push(PresetVendorMiss::Filament {
                slot: index + 1,
                name,
            });
        }
    }
}
