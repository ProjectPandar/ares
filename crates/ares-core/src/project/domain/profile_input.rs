//! STL Model import (`Format/STL.cpp:17-40`, `Model.cpp:485-500,1254-1264,2600-2615`).

mod apply;
mod cli_machine_limits;
mod mapped_prime_tower;
mod stl;
mod stl_settings;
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
        if filament_count > 0 {
            resize_mixed_filament_metadata(raw, filament_count, filament_count);
        }
        if upward_compatible_machine && !raw.contains_key("upward_compatible_machine") {
            raw.insert_strings(
                "upward_compatible_machine",
                &self.settings.printer.remaining.upward_compatible_machine.0,
            );
        }
        resize_cli_preset_groups(raw, filament_count + 2, false);
    }

    pub(crate) fn initialize_non_bbl_saved_cli_project_config(&mut self) {
        // CLI::run:1893,2528-2529: neither import nor preset loading sets filament_count.
        resize_cli_preset_groups(&mut self.documents.project_settings_raw, 2, true);
    }

    /// 3MF selected-profile entry (`OrcaSlicer.cpp:1624-1640` loads the
    /// embedded config as the full-config base; `:2750-2812 update_full_config`
    /// overlays every key the loaded presets supply and keeps the rest).
    pub(crate) fn from_3mf_with_profiles(
        input: &[u8],
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
        plate: Option<u32>,
        edits: &crate::plater::PlaterEdits,
    ) -> Result<(Self, crate::options::flush_matrix::PreparationContext), SliceError> {
        let (mut project, preparation) = crate::project::load_project_for_profiles(input)?;
        project.apply_plater_edits(edits);
        project.apply_profiles_for_slice(profile, overrides, plate, preparation)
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

/// OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):
/// `OrcaSlicer.cpp:4414-4443` classification with the `:4641-4673` plate-0
/// offsets: `Some([dx, dy])` for shrink 1 (bed-center delta) and shrink 2
/// (plain object-bbox centering), `None` otherwise (shrink 0). The
/// shared-center, exclude-area, and wipe-tower-inclusive-bbox refinements
/// of shrink 2 are deferred. Widths/heights truncate to int like upstream
/// (`:1903-1909`, `:4373-4376`). The current bed comes from the fully parsed typed
/// config — `OrcaSlicer.cpp:4350,4354` `opt<ConfigOptionPoints>(
/// "printable_area")`/`opt_float("printable_height")` over a config that
/// carries the `PrintConfigDef` defaults. An unrecorded old bed dimension
/// takes the current one (`:4377-4382`) and the classification proceeds.
fn shrink_to_new_bed_offset(
    old: &ProjectSettingsRaw,
    settings: &crate::ProjectSettings,
    (bbox_min, bbox_max): ([f64; 3], [f64; 3]),
) -> Option<[f64; 2]> {
    let area = &settings.printer.remaining.printable_area.0;
    let new_width = (area[2].x - area[0].x) as i32;
    let new_depth = (area[2].y - area[0].y) as i32;
    let new_height = settings.printer.remaining.printable_height.0 as i32;
    let old_area = old
        .get("printable_area")
        .cloned()
        .unwrap_or(RawConfigValue::List(Vec::new()));
    let (mut old_width, mut old_depth) = printable_bed_size(&old_area);
    let mut old_height = printable_height(old).unwrap_or(0.0);
    if old_width == 0.0 {
        old_width = new_width as f64;
    }
    if old_depth == 0.0 {
        old_depth = new_depth as f64;
    }
    if old_height == 0.0 {
        old_height = new_height as f64;
    }
    let (old_width, old_depth, old_height) =
        (old_width as i32, old_depth as i32, old_height as i32);
    let shrink = if old_width > new_width || old_depth > new_depth || old_height > new_height {
        2
    } else if old_width < new_width || old_depth < new_depth {
        1
    } else {
        0
    };
    if shrink == 0 {
        return None;
    }
    if shrink == 2 {
        // `OrcaSlicer.cpp:4654-4673`: center the object bbox on the new bed center.
        return Some([
            new_width as f64 / 2.0 - (bbox_min[0] + bbox_max[0]) * 0.5,
            new_depth as f64 / 2.0 - (bbox_min[1] + bbox_max[1]) * 0.5,
        ]);
    }
    Some([
        new_width as f64 / 2.0 - old_width as f64 / 2.0,
        new_depth as f64 / 2.0 - old_depth as f64 / 2.0,
    ])
}

/// Old bed-size loading (`OrcaSlicer.cpp:1899-1904`): the diagonal-corner
/// difference of the embedded `printable_area`; fewer than four parsable points
/// leave the old bed size at zero (`:1901` guard) for the caller to substitute.
fn printable_bed_size(area: &RawConfigValue) -> (f64, f64) {
    let points = point_pairs(area);
    if points.len() < 4 {
        return (0.0, 0.0);
    }
    let first = &points[0];
    let diagonal = &points[2];
    (diagonal.0 - first.0, diagonal.1 - first.1)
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
/// re-centering delta (`set_at(…, 0)`); absent keys stay absent.
fn shift_wipe_tower(raw: &mut ProjectSettingsRaw, [offset_x, offset_y]: [f64; 2]) {
    for (key, offset) in [("wipe_tower_x", offset_x), ("wipe_tower_y", offset_y)] {
        let Some(value) = raw.get(key).cloned() else {
            continue;
        };
        let Some(shifted) = shift_first_slot(&value, offset) else {
            continue;
        };
        raw.insert(key.to_owned(), shifted);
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
mod stl_mesh;

pub(crate) use overlay::SelectedProfile;
use overlay::{OverlayContext, machine_switch, merged_profile_raw};
pub(super) use stl_mesh::index_stl_vertices;
