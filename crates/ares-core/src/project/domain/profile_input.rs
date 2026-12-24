//! STL Model import (`Format/STL.cpp:17-40`, `Model.cpp:485-500,1254-1264,2600-2615`).

mod cli_machine_limits;
mod mapped_prime_tower;
mod recenter;
pub(crate) use recenter::SavedCliBed;
mod stl;
mod stl_settings;
pub(super) use stl_settings::compose as compose_stl_settings;
mod three_mf;

use super::{
    Project, ProjectInstance, ProjectModel, ProjectObject,
    documents::{PlateMetadata, ProjectDocuments},
};
use crate::{
    SliceError,
    project::{
        filament_sequence::FilamentSequences,
        model_settings::ModelSettings,
        raw_settings::{ProjectSettingsRaw, RawConfigValue},
        slice_info::{SliceInfo, SliceInfoHeader},
    },
};

// PrintConfig.cpp:11475-11488: all seven members share one typed resize.
fn resize_mixed_filament_metadata(
    raw: &mut ProjectSettingsRaw,
    old_count: usize,
    new_count: usize,
) {
    use crate::options::registry::{OptionValueKind, option_definition};

    for key in [
        "filament_is_mixed",
        "filament_mixed_components",
        "filament_mixed_sublayer_ratios",
        "filament_mixed_gradient",
        "filament_mixed_gradient_range",
        "filament_mixed_gradient_curve",
        "filament_mixed_gradient_per_part",
    ] {
        let definition = option_definition(key).unwrap();
        let empty = match definition.kind {
            OptionValueKind::Bools => RawConfigValue::Flag(false),
            OptionValueKind::Strings => RawConfigValue::Text(String::new()),
            _ => unreachable!("mixed metadata members are coBools or coStrings"),
        };
        let mut values = match raw.get(key) {
            Some(RawConfigValue::List(values)) => values.clone(),
            Some(_) => unreachable!("normalized vectors contain logical slots"),
            None if definition.kind == OptionValueKind::Strings => {
                crate::options::unescape_strings_cstyle(definition.default_wire_value)
                    .unwrap()
                    .into_iter()
                    .map(RawConfigValue::Text)
                    .collect()
            }
            None => definition
                .default_wire_value
                .split(',')
                .map(|value| RawConfigValue::Text(value.to_owned()))
                .collect(),
        };
        values.truncate(old_count);
        values.resize(new_count, empty);
        raw.insert(key.to_owned(), RawConfigValue::List(values));
    }
}

impl Project {
    /// The CLI `filament_count` variable of `CLI::run`: the embedded
    /// project's `filament_settings_id` size (`current_filaments_name`,
    /// `OrcaSlicer.cpp:1768`) — the load-settings overlay never
    /// recomputes it (`:2272-2273` only fills a zero count).
    pub(crate) fn cli_filament_count(&self) -> usize {
        self.documents
            .project_settings_raw
            .get("filament_settings_id")
            .map_or(0, crate::project::raw_settings::RawConfigValue::len)
    }

    /// `upward_compatible_machine` says whether the route creates that key. The CLI's 3MF
    /// import reads it with create=true only for a BBL-family 3MF (`OrcaSlicer.cpp:1759, 1894`);
    /// STL --load-settings does not perform that read.
    pub(crate) fn initialize_cli_loaded_project_config(
        &mut self,
        filament_count: usize,
        upward_compatible_machine: bool,
    ) {
        let raw = &mut self.documents.project_settings_raw;
        // OrcaSlicer.cpp:4243-4244: both arguments are loaded logical slots.
        // Keep trailing mixed flags so the CLI load gate can still see a slot
        // that has no filament of its own.
        if filament_count > 0 {
            let flags = raw
                .get("filament_is_mixed")
                .map_or(0, crate::project::raw_settings::RawConfigValue::len);
            let orphan =
                (filament_count..flags).any(|slot| crate::options::slot_is_mixed(raw, slot));
            let keep = if orphan {
                flags.max(filament_count)
            } else {
                filament_count
            };
            resize_mixed_filament_metadata(raw, keep, keep);
        }
        if upward_compatible_machine && !raw.contains_key("upward_compatible_machine") {
            raw.insert_strings(
                "upward_compatible_machine",
                &self.settings.printer.remaining.upward_compatible_machine.0,
            );
        }
        if !raw.contains_key("print_compatible_printers") {
            raw.insert_strings("print_compatible_printers", &[]);
        }
        resize_cli_preset_groups(raw, filament_count + 2, false);
    }

    pub(crate) fn initialize_non_bbl_saved_cli_project_config(&mut self) {
        // CLI::run:1893,2528-2529: neither import nor preset loading sets filament_count.
        resize_cli_preset_groups(&mut self.documents.project_settings_raw, 2, true);
    }
}

// CLI::run:3202-3205 grows with empty strings or truncates longer groups.
fn resize_cli_preset_groups(raw: &mut ProjectSettingsRaw, columns: usize, create_missing: bool) {
    for key in ["different_settings_to_system", "inherits_group"] {
        let mut strings: Vec<String> = match raw.get(key) {
            Some(RawConfigValue::List(items)) => items
                .iter()
                .map(|item| match item {
                    RawConfigValue::Text(text) => text.clone(),
                    other => other.token().unwrap_or_default(),
                })
                .collect(),
            Some(RawConfigValue::Text(token)) => token.split(';').map(str::to_owned).collect(),
            None if create_missing => Vec::new(),
            _ => continue,
        };
        strings.resize(columns, String::new());
        raw.insert_strings(key, &strings);
    }
}

/// `OrcaSlicer.cpp:4641–4652`: center delta with the same plate origin.
fn larger_bed_offset(old: [i32; 2], new: [i32; 2]) -> [f64; 2] {
    std::array::from_fn(|axis| (f64::from(new[axis]) - f64::from(old[axis])) / 2.0)
}

fn bed_center_offset(center: [f64; 2], (min, max): ([f64; 3], [f64; 3])) -> [f64; 2] {
    std::array::from_fn(|axis| center[axis] - (min[axis] + max[axis]) * 0.5)
}

mod overlay;

pub(crate) use overlay::SelectedProfile;
use overlay::{OverlayContext, machine_switch, merged_profile_raw};
