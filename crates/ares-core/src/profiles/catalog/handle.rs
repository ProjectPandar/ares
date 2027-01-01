use super::*;
use crate::{ConfigOverrides, PresetEdit, ProfileSelection, ProjectSettings};

impl PresetCatalogHandle {
    /// Selectable printers in collection order (`Preset.cpp:3355`), grouped
    /// by their owning vendor. `PresetComboBoxes.cpp:1170-1186` skips presets
    /// that are not visible: load-time visibility is
    /// `instantiation != "false"` (`Preset.cpp:1663`), and printers with
    /// unresolvable parents never enter the collection (`Preset.cpp:1685-1691`).
    /// The installed printers (`set_installed_printers`) then hide the
    /// printers `set_visible_from_appconfig` hides. Model and variant are the
    /// resolved config values.
    pub fn printers(&self) -> Vec<SelectablePrinter> {
        let catalog = self.catalog();
        catalog
            .printer_identities()
            .filter(|(position, model, variant)| {
                catalog.is_visible_printer(*position, (model, variant))
            })
            .map(|(position, printer_model, printer_variant)| {
                let document = catalog.document(position);
                SelectablePrinter {
                    vendor: if catalog.is_user_scope(position) {
                        "user".to_owned()
                    } else {
                        catalog.vendor_name(position).to_owned()
                    },
                    name: document.name.clone(),
                    printer_model,
                    printer_variant,
                }
            })
            .collect()
    }

    pub fn name_taken(&self, kind: ProfileKind, name: &str) -> bool {
        self.catalog().name_taken(kind, name)
    }

    /// Version a saved user preset receives for this preset's collection
    /// (`PresetBundle.cpp:7987-7991`).
    pub fn preset_version(&self, kind: ProfileKind, name: &str) -> Option<String> {
        let catalog = self.catalog();
        let position = catalog.selectable_position(kind, name)?;
        catalog
            .vendor_version(position)
            .filter(|version| !version.is_empty())
            .and_then(crate::project::preset_version::parse)
    }

    pub fn process_name_taken(&self, name: &str) -> bool {
        self.name_taken(ProfileKind::Process, name)
    }

    /// The selected profiles composed as typed settings, with each named
    /// preset draft edit and the direct project overrides applied last.
    pub fn composed_settings(
        &self,
        selection: &ProfileSelection,
        edits: &[PresetEdit],
        overrides: &ConfigOverrides,
    ) -> Result<ProjectSettings, SliceError> {
        let composed = self.catalog().compose_with_edits(selection, edits)?;
        let builder = crate::options::json_deserialize::with_overrides::deserialize_config_values_ref_with_overrides(
            composed.raw.as_map(),
            overrides,
        )
        .map_err(SliceError::InvalidInput)?;
        Ok(builder.resolve())
    }

    pub fn filter_compatible(
        &self,
        printer: &str,
        process: Option<&str>,
    ) -> Result<FilteredPresets, SliceError> {
        crate::profiles::compatible::filter_with_catalog(self.catalog(), printer, process)
    }

    /// The print a selection of `printer` holds after `PresetBundle::update_compatible` with
    /// `PresetSelectCompatibleType::Always`: `current` while compatible, else the best
    /// `PreferedPrintProfileMatch` against `current` and the printer's `default_print_profile`
    /// (`PresetBundle.cpp:8635-8639`), or the initialized collection default
    /// when no ordinary print is compatible. A `current` that names no loaded print, such as
    /// `""`, is a cleared selection (`Preset.cpp:4335-4357`).
    pub fn compatible_print(
        &self,
        printer: &str,
        current: Option<&str>,
    ) -> Result<Option<String>, SliceError> {
        crate::profiles::compatible::compatible_print(self.catalog(), printer, current)
    }

    /// The installed filament set after `PresetBundle::load_installed_filaments`
    /// seeds it (`PresetBundle.cpp:2541-2600`).
    pub fn installed_filaments(&self, installed: &[String]) -> Result<Vec<String>, SliceError> {
        crate::profiles::compatible::installed_filaments(self.catalog(), installed)
    }

    /// The filament of each slot after `PresetBundle::update_compatible(Always)`
    /// (`PresetBundle.cpp:8650-8673`) for the printer and process, with the
    /// system filaments of `installed` visible.
    pub fn select_compatible_filaments(
        &self,
        (printer, process): (&str, Option<&str>),
        filaments: &[String],
        installed: &[String],
    ) -> Result<Vec<String>, SliceError> {
        crate::profiles::compatible::select_compatible_filaments(
            self.catalog(),
            (printer, process),
            filaments,
            installed,
        )
    }
}
