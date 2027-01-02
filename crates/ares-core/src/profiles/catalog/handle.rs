use super::*;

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

    /// Dependency dialog choices (`Tab.cpp:8663-8682`): every non-default selectable
    /// preset of `kind` in collection order. For printers, only presets whose
    /// `printer_technology` matches the active printer's technology are kept.
    pub fn dependency_choices(
        &self,
        kind: ProfileKind,
        active_printer: Option<&str>,
    ) -> Result<Vec<String>, SliceError> {
        let catalog = self.catalog();
        let technology = if kind == ProfileKind::Machine {
            Some(match active_printer {
                None | Some("") => "FFF".to_owned(),
                Some(name) => {
                    let position = catalog
                        .selectable_position(ProfileKind::Machine, name)
                        .filter(|position| catalog.missing_parent(*position).is_none())
                        .ok_or_else(|| invalid(format!("printer preset '{name}' was not found")))?;
                    preset_printer_technology(catalog, position)?
                }
            })
        } else {
            None
        };
        let mut choices = Vec::new();
        for position in catalog.selectable_positions(kind) {
            if catalog.missing_parent(*position).is_some() || catalog.is_default(*position) {
                continue;
            }
            let keep = match technology.as_deref() {
                Some(technology) => preset_printer_technology(catalog, *position)? == technology,
                None => true,
            };
            if keep {
                choices.push(catalog.document(*position).name.clone());
            }
        }
        Ok(choices)
    }

    /// Whether a named preset fits the active printer and process (`Preset.cpp:771-851`).
    pub fn preset_compatible(
        &self,
        kind: ProfileKind,
        name: &str,
        printer: Option<&str>,
        process: Option<&str>,
    ) -> bool {
        crate::profiles::compatible::preset_compatible(self.catalog(), kind, name, printer, process)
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

fn preset_printer_technology(catalog: &Catalog, position: usize) -> Result<String, SliceError> {
    let values = catalog.resolved_values(position, &["printer_technology"])?;
    Ok(values
        .get("printer_technology")
        .and_then(|value| value.token())
        .unwrap_or_else(|| "FFF".to_owned()))
}
