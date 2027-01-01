//! `VendorProfile::PrinterModel` loading from a vendor's
//! `machine_model_list` (`PresetBundle.cpp:4712-4821`).

use super::ProfileDocument;
use super::document::VendorModelEntry;
use crate::project::raw_settings::RawConfigValue;

/// The `VendorProfile::PrinterModel` fields the sidebar reads.
#[derive(Clone)]
pub(in crate::profiles) struct PrinterModelProfile {
    pub(in crate::profiles) id: String,
    pub(in crate::profiles) name: String,
    /// `model_id`, the printer type of `Preset::get_printer_type`.
    pub(in crate::profiles) model_id: String,
    /// `VendorProfile::PrinterModel::variants`, the distinct `nozzle_diameter` entries.
    pub(in crate::profiles) variants: Vec<String>,
    pub(in crate::profiles) default_materials: Vec<String>,
    pub(in crate::profiles) not_support_bed_types: Vec<String>,
    pub(in crate::profiles) bed_model: String,
    pub(in crate::profiles) bed_texture: String,
    pub(in crate::profiles) bottom_texture_end_name: String,
    pub(in crate::profiles) use_double_extruder_default_texture: String,
    pub(in crate::profiles) bottom_texture_rect: String,
    pub(in crate::profiles) bottom_texture_rect_longer: String,
    pub(in crate::profiles) middle_texture_rect: String,
}

/// Parses one machine model file; `None` when the model has no id or no
/// nozzle variant, which upstream does not add (`PresetBundle.cpp:4819-4820`).
pub(super) fn printer_model(
    entry: &VendorModelEntry,
    document: &ProfileDocument,
) -> Option<PrinterModelProfile> {
    // `:4728-4813`: keys are matched with `boost::iequals`.
    let text = |key: &str| {
        document
            .fields
            .iter()
            .find(|(field, _)| field.eq_ignore_ascii_case(key))
            .and_then(|(_, value)| match value {
                RawConfigValue::Text(text) => Some(text.as_str()),
                _ => None,
            })
    };
    // `:4739-4752`: one variant per distinct `nozzle_diameter` entry.
    let mut variants: Vec<String> = Vec::new();
    for variant in strings(text("nozzle_diameter")) {
        if !variants.contains(&variant) {
            variants.push(variant);
        }
    }
    if entry.name.is_empty() || variants.is_empty() {
        return None;
    }
    Some(PrinterModelProfile {
        id: entry.name.clone(),
        // `:4731-4734`: the `name` key.
        name: document.name.clone(),
        // `:4735-4738`: the `model_id` key.
        model_id: text("model_id").unwrap_or_default().to_owned(),
        variants,
        // `:4786-4797` (`default_materials`) and `:4798-4809` (`not_support_bed_type`).
        default_materials: sorted_list(text("default_materials")),
        not_support_bed_types: sorted_list(text("not_support_bed_type")),
        bed_model: text("bed_model").unwrap_or_default().to_owned(),
        bed_texture: text("bed_texture").unwrap_or_default().to_owned(),
        bottom_texture_end_name: text("bottom_texture_end_name")
            .unwrap_or_default()
            .to_owned(),
        use_double_extruder_default_texture: text("use_double_extruder_default_texture")
            .unwrap_or_default()
            .to_owned(),
        bottom_texture_rect: text("bottom_texture_rect").unwrap_or_default().to_owned(),
        bottom_texture_rect_longer: text("bottom_texture_rect_longer")
            .unwrap_or_default()
            .to_owned(),
        middle_texture_rect: text("middle_texture_rect").unwrap_or_default().to_owned(),
    })
}

/// `unescape_strings_cstyle` (`Config.cpp:146`); a malformed list is logged
/// upstream and leaves no values here.
fn strings(value: Option<&str>) -> Vec<String> {
    value
        .and_then(|value| crate::options::unescape_strings_cstyle(value).ok())
        .unwrap_or_default()
}

/// `sort_remove_duplicates` and the leading empty entry erase
/// (`PresetBundle.cpp:4790-4794`, `:4802-4806`).
fn sorted_list(value: Option<&str>) -> Vec<String> {
    let mut values = strings(value);
    values.sort();
    values.dedup();
    if values.first().is_some_and(String::is_empty) {
        values.remove(0);
    }
    values
}

impl super::Catalog {
    /// `VendorProfile::PrinterModel` of one vendor id by model id
    /// (`PresetUtils::system_printer_model`, `Preset.cpp:5262-5274`).
    pub(in crate::profiles) fn vendor_model_by_id(
        &self,
        vendor_id: &str,
        model_id: &str,
    ) -> Option<&PrinterModelProfile> {
        let scope = self.vendor_ids.iter().position(|id| id == vendor_id)?;
        self.vendor_models[scope]
            .iter()
            .find(|model| model.id == model_id)
    }

    /// First vendor in `PresetBundle::vendors` (`std::map` by vendor id) whose
    /// models list `name` (`Preset::get_printer_type`, `Preset.cpp:1014-1028`;
    /// `PresetBundle::get_current_vendor_type`, `PresetBundle.cpp:1198-1230`).
    pub(in crate::profiles) fn vendor_model_by_name_first(
        &self,
        name: &str,
    ) -> Option<(&str, &PrinterModelProfile)> {
        for scope in self.vendor_scopes_in_map_order() {
            if let Some(model) = self.vendor_models[scope]
                .iter()
                .find(|model| model.name == name)
            {
                return Some((self.vendor_ids[scope].as_str(), model));
            }
        }
        None
    }

    /// `PresetBundle::get_stl_model_for_printer_model` (`PresetBundle.cpp:1566-1591`):
    /// only the model name, and the last vendor in `vendors` order wins because
    /// the inner `break` does not leave the outer vendor loop.
    pub(in crate::profiles) fn vendor_model_by_name_last(
        &self,
        name: &str,
    ) -> Option<(&str, &PrinterModelProfile)> {
        let mut found = None;
        for scope in self.vendor_scopes_in_map_order() {
            if let Some(model) = self.vendor_models[scope]
                .iter()
                .find(|model| model.name == name)
            {
                found = Some((self.vendor_ids[scope].as_str(), model));
            }
        }
        found
    }

    /// `PresetBundle::get_texture_for_printer_model` (`PresetBundle.cpp:1538-1563`):
    /// name OR id, last vendor in `vendors` order wins.
    pub(in crate::profiles) fn vendor_model_by_name_or_id_last(
        &self,
        key: &str,
    ) -> Option<(&str, &PrinterModelProfile)> {
        let mut found = None;
        for scope in self.vendor_scopes_in_map_order() {
            if let Some(model) = self.vendor_models[scope]
                .iter()
                .find(|model| model.name == key || model.id == key)
            {
                found = Some((self.vendor_ids[scope].as_str(), model));
            }
        }
        found
    }

    fn vendor_scopes_in_map_order(&self) -> Vec<usize> {
        let mut scopes: Vec<usize> = (0..self.vendor_ids.len()).collect();
        scopes.sort_by(|&left, &right| self.vendor_ids[left].cmp(&self.vendor_ids[right]));
        scopes
    }
}
