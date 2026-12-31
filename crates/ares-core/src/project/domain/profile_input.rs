//! STL Model import (`Format/STL.cpp:17-40`, `Model.cpp:485-500,1254-1264,2600-2615`).

mod bed_default;
mod cli_machine_limits;
mod mapped_prime_tower;
pub(crate) use mapped_prime_tower::MappingOutcome;
mod recenter;
mod refresh_base;
pub(crate) use recenter::SavedCliBed;
pub(super) use refresh_base::refresh_base;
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
    },
};

// PrintConfig.cpp:11475-11488: all seven members share one typed resize.
pub(in crate::project) fn resize_mixed_filament_metadata(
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
        self.cli_filament_count.unwrap_or_else(|| {
            self.documents
                .project_settings_raw
                .get("filament_settings_id")
                .map_or(0, crate::project::raw_settings::RawConfigValue::len)
        })
    }

    pub(crate) fn bind_cli_filament_count(&mut self, count: usize) {
        self.cli_filament_count = Some(count);
    }

    /// `OrcaSlicer.cpp:4243-4244`: resize the mixed-filament metadata for the
    /// CLI-loaded filament count; BBL-family collection defaults are created in
    /// the project settings load path (`OrcaSlicer.cpp:1759,1894`).
    pub(crate) fn initialize_cli_loaded_project_config(&mut self, filament_count: usize) {
        let create_missing_groups = self.documents.config_composer == super::ConfigComposer::CliRun;
        let bbl_flag = self.documents().cli_bbl_3mf || self.documents().amf_inches_seen;
        let raw = &mut self.documents.project_settings_raw;
        // OrcaSlicer.cpp:1894-1899 is CLI::run; the app's config is full_fff_config
        // (PresetBundle.cpp:5823-5841) and must not recreate an empty group vector.
        if bbl_flag && create_missing_groups {
            crate::project::load::initialize_bbl_family_defaults(raw);
        }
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
        // OrcaSlicer.cpp:3344 creates print_compatible_printers on CLI::run; the app stores a
        // non-empty list only (PresetBundle.cpp:6126-6146).
        if create_missing_groups && !raw.contains_key("print_compatible_printers") {
            raw.insert_strings("print_compatible_printers", &[]);
        }
        resize_cli_preset_groups(raw, filament_count + 2, create_missing_groups);
    }

    pub(crate) fn initialize_non_bbl_saved_cli_project_config(&mut self) {
        // CLI::run:1893,2528-2529: neither import nor preset loading sets filament_count.
        let create_missing_groups = self.documents.config_composer == super::ConfigComposer::CliRun;
        if !self
            .documents
            .project_settings_raw
            .contains_key("print_compatible_printers")
        {
            self.documents
                .project_settings_raw
                .insert_strings("print_compatible_printers", &[]);
        }
        resize_cli_preset_groups(
            &mut self.documents.project_settings_raw,
            2,
            create_missing_groups,
        );
    }

    pub fn validate_loaded_config(&self) -> Result<(), SliceError> {
        self.settings
            .validate_loaded_config(&self.documents.project_settings_raw, true)
    }
}

// CLI::run:3202-3205 creates both groups and grows with empty strings or truncates longer groups.
// The app's full_fff_config stores only non-empty groups, so it resizes existing ones only.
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
            None => continue,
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

fn saved_bed_size(raw: &ProjectSettingsRaw) -> [f64; 3] {
    let (width, depth) = match raw.get("printable_area") {
        Some(area) => printable_bed_size(area),
        None => default_printable_area_size(),
    };
    [width, depth, printable_height(raw).unwrap_or(0.0)]
}

/// `OrcaSlicer.cpp:1899`: `option<ConfigOptionPoints>("printable_area", true)`
/// creates the definition default 200x200 when the key is missing.
pub(super) fn default_printable_area_size() -> (f64, f64) {
    let definition = crate::option_definition("printable_area")
        .expect("printable_area has a definition default");
    let value =
        crate::options::json_deserialize::decode(definition.kind, definition.default_wire_value)
            .expect("printable_area default decodes");
    printable_bed_size(&value)
}

/// Old bed-size loading (`OrcaSlicer.cpp:1899-1905`): the bounding-box size of
/// the embedded `printable_area`; fewer than four parsable points leave the
/// old bed size at zero (`:1901` guard) for the caller to substitute.
fn printable_bed_size(area: &RawConfigValue) -> (f64, f64) {
    let points = point_pairs(area);
    if points.len() < 4 {
        return (0.0, 0.0);
    }
    let (mut min_x, mut max_x) = (points[0].0, points[0].0);
    let (mut min_y, mut max_y) = (points[0].1, points[0].1);
    for &(x, y) in &points[1..] {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    (max_x - min_x, max_y - min_y)
}

fn printable_height(raw: &ProjectSettingsRaw) -> Option<f64> {
    match raw.get("printable_height") {
        Some(RawConfigValue::Text(token)) => token.trim().parse().ok(),
        Some(RawConfigValue::Number(number)) => number.as_f64(),
        _ => None,
    }
}

/// `ConfigOptionPoints` wire entries (`"0x0"`, `"220x220"`) as coordinate
/// pairs; unparsable entries are skipped (the typed layer owns parse
/// diagnostics for config values).
fn point_pairs(value: &RawConfigValue) -> Vec<(f64, f64)> {
    let tokens: Vec<String> = match value {
        RawConfigValue::List(items) => items
            .iter()
            .filter_map(|item| match item {
                RawConfigValue::Text(token) => Some(token.clone()),
                RawConfigValue::Number(number) => Some(number.to_string()),
                _ => None,
            })
            .collect(),
        RawConfigValue::Text(token) => token.split(';').map(str::to_owned).collect(),
        _ => Vec::new(),
    };
    tokens
        .iter()
        .filter_map(|token| {
            let (x, y) = token.trim().split_once('x')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect()
}

/// `OrcaSlicer.cpp:4038-4048`: the plate-0 wipe tower rides the
/// re-centering delta (`set_at(…, 0)`). The upstream config already holds
/// the FullPrintConfig defaults (`:4251-4253`), so an absent sparse raw key
/// materializes the shifted default position.
fn shift_wipe_tower(
    raw: &mut ProjectSettingsRaw,
    [offset_x, offset_y]: [f64; 2],
    defaults: [f64; 2],
) {
    for (axis, (key, offset)) in [("wipe_tower_x", offset_x), ("wipe_tower_y", offset_y)]
        .into_iter()
        .enumerate()
    {
        if let Some(value) = raw.get(key).cloned() {
            if let Some(shifted) = shift_first_slot(&value, offset) {
                raw.insert(key.to_owned(), shifted);
            }
            continue;
        }
        raw.insert(
            key.to_owned(),
            RawConfigValue::List(vec![RawConfigValue::Text(format!(
                "{}",
                defaults[axis] + offset
            ))]),
        );
    }
}

fn shift_first_slot(value: &RawConfigValue, offset: f64) -> Option<RawConfigValue> {
    let mut items = match value {
        RawConfigValue::List(items) => items.clone(),
        _ => return None,
    };
    let first = items.first()?;
    let position: f64 = first.token()?.trim().parse().ok()?;
    items[0] = RawConfigValue::Text(format!("{}", position + offset));
    Some(RawConfigValue::List(items))
}

mod overlay;

pub(crate) use overlay::SelectedProfile;
use overlay::{OverlayContext, check_variant_change, machine_switch, merged_profile_raw};
