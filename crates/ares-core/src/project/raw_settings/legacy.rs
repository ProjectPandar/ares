use std::collections::BTreeMap;

use super::{ProjectSettingsRaw, RawConfigValue};

type RawEntry = (String, RawConfigValue);

pub(crate) fn normalize_legacy_array(
    mut key: String,
    values: Vec<RawConfigValue>,
) -> Option<RawEntry> {
    let mut wire = String::new();
    crate::options::legacy::handle_legacy_scalar(&mut key, &mut wire);
    if key.is_empty() {
        return None;
    }
    let Some(definition) = crate::options::registry::option_definition(&key) else {
        return Some((key, RawConfigValue::List(values)));
    };
    let Ok(array_wire) = crate::options::json_deserialize::encode_array(definition.kind, &values)
    else {
        return Some((key, RawConfigValue::List(values)));
    };
    wire.push_str(&array_wire);
    crate::options::legacy::handle_legacy_scalar(&mut key, &mut wire);
    if key.is_empty() {
        return None;
    }
    let value = if matches!(
        definition.kind,
        crate::options::registry::OptionValueKind::Bools
            | crate::options::registry::OptionValueKind::BoolsNullable
            | crate::options::registry::OptionValueKind::Enums
            | crate::options::registry::OptionValueKind::EnumsNullable
    ) {
        if wire == array_wire {
            RawConfigValue::List(values)
        } else if wire.is_empty() {
            RawConfigValue::List(Vec::new())
        } else {
            RawConfigValue::List(
                wire.split(',')
                    .map(|item| RawConfigValue::Text(item.to_owned()))
                    .collect(),
            )
        }
    } else if crate::options::json_deserialize::is_vector(definition.kind) {
        crate::options::json_deserialize::decode(definition.kind, &wire)
            .unwrap_or(RawConfigValue::Text(wire))
    } else {
        RawConfigValue::Text(wire)
    };
    Some((key, value))
}

fn normalize_legacy_scalar(mut key: String, mut token: String) -> Option<RawEntry> {
    crate::options::legacy::handle_legacy_scalar(&mut key, &mut token);
    (!key.is_empty()).then_some((key, RawConfigValue::Text(token)))
}

fn normalize_legacy_non_string(mut key: String, value: RawConfigValue) -> Option<RawEntry> {
    let mut token = value.token().unwrap_or_default();
    crate::options::legacy::handle_legacy_scalar(&mut key, &mut token);
    (!key.is_empty()).then_some((key, RawConfigValue::Text(token)))
}

fn normalize_legacy_non_wire(mut key: String, value: RawConfigValue) -> Option<RawEntry> {
    let mut token = String::new();
    crate::options::legacy::handle_legacy_scalar(&mut key, &mut token);
    (!key.is_empty()).then_some((key, value))
}

fn decode_scalar_entry(key: &str, value: RawConfigValue) -> (RawConfigValue, Option<&'static str>) {
    let RawConfigValue::Text(token) = &value else {
        return (value, None);
    };
    let Some(definition) = crate::options::registry::option_definition(key) else {
        return (value, None);
    };
    if definition.kind != crate::options::registry::OptionValueKind::String {
        return (value, None);
    }
    match crate::options::model_config_deserialize::wire::decode_scalar_string(token) {
        Ok(decoded) => (RawConfigValue::Text(decoded), None),
        Err(_) => {
            // Emulate `option(key, true)` creating the default before `deserialize`
            // returns false and aborts the load loop.
            let default = crate::options::json_deserialize::decode(
                definition.kind,
                definition.default_wire_value,
            )
            .unwrap_or_else(|_| RawConfigValue::Text(String::new()));
            (default, Some(definition.key))
        }
    }
}

fn raw_is(value: &RawConfigValue, expected: &str) -> Option<bool> {
    match value {
        RawConfigValue::Text(text) => Some(text == expected),
        RawConfigValue::Number(number) => Some(number.to_string() == expected),
        RawConfigValue::Flag(flag) => Some((if *flag { "1" } else { "0" }) == expected),
        RawConfigValue::List(values) if values.len() == 1 => raw_is(&values[0], expected),
        RawConfigValue::List(_) => None,
        RawConfigValue::Object(_) | RawConfigValue::Null => Some(false),
    }
}

fn raw_contains(value: &RawConfigValue, needle: &str) -> Option<bool> {
    match value {
        RawConfigValue::Text(text) => Some(text.contains(needle)),
        RawConfigValue::Number(number) => Some(number.to_string().contains(needle)),
        RawConfigValue::Flag(flag) => Some((if *flag { "1" } else { "0" }).contains(needle)),
        RawConfigValue::List(values) => {
            let mut any = false;
            for value in values {
                let hit = raw_contains(value, needle)?;
                any |= hit;
            }
            Some(any)
        }
        RawConfigValue::Object(_) | RawConfigValue::Null => Some(false),
    }
}

fn normalize_legacy_entry(key: String, value: RawConfigValue) -> Option<(String, RawConfigValue)> {
    match value {
        RawConfigValue::List(values)
            if !values.is_empty() && crate::options::json_deserialize::is_string_array(&values) =>
        {
            normalize_legacy_array(key, values)
        }
        RawConfigValue::Text(token) => normalize_legacy_scalar(key, token),
        other @ (RawConfigValue::Number(_) | RawConfigValue::Flag(_)) => {
            normalize_legacy_non_string(key, other)
        }
        other => normalize_legacy_non_wire(key, other),
    }
}

fn apply_legacy_changes(
    map: &mut BTreeMap<String, RawConfigValue>,
    entries: Vec<(String, RawConfigValue)>,
) -> Vec<(&'static str, bool)> {
    let mut moved_keys = std::collections::BTreeSet::new();
    let mut derived = Vec::new();
    for (key, value) in entries {
        let original_key = key.clone();
        if let RawConfigValue::Text(token) = &value
            && let Some(assignment) = crate::options::legacy::handle_legacy_derived(&key, token)
        {
            derived.push(assignment);
        }
        let Some((new_key, new_value)) = normalize_legacy_entry(key, value) else {
            continue;
        };
        if !moved_keys.contains(&new_key)
            && map.contains_key(&new_key)
            && new_key.as_str() > original_key.as_str()
        {
            continue;
        }
        moved_keys.insert(new_key.clone());
        map.insert(new_key, new_value);
    }
    derived
}

fn may_change_legacy_entry(key: &str, value: &RawConfigValue) -> bool {
    match value {
        RawConfigValue::Number(_) | RawConfigValue::Flag(_) => return true,
        RawConfigValue::List(_)
            if crate::option_definition(key).is_some_and(|definition| {
                !crate::options::json_deserialize::is_vector(definition.kind)
            }) =>
        {
            return true;
        }
        _ => {}
    }
    if key.starts_with("ixex_")
        || crate::options::is_obsolete_input(key)
        || crate::options::find_explicit_rule(key).is_some()
    {
        return true;
    }
    let is = |expected| raw_is(value, expected).unwrap_or(true);
    let has = |needle| raw_contains(value, needle).unwrap_or(true);
    match key {
        "curr_bed_type" => is("SuperTack Plate"),
        "timelapse_type" => is("2"),
        "support_type" => is("normal") || is("tree") || is("hybrid(auto)"),
        "support_base_pattern" => is("none"),
        "tree_support_wall_count" => is("-1"),
        "wall_infill_order" => {
            is("inner wall/outer wall/infill")
                || is("infill/inner wall/outer wall")
                || is("outer wall/inner wall/infill")
                || is("infill/outer wall/inner wall")
                || is("inner-outer-inner wall/infill")
        }
        "overhang_fan_threshold" => is("5%"),
        "nozzle_volume_type"
        | "default_nozzle_volume_type"
        | "printer_extruder_variant"
        | "print_extruder_variant"
        | "filament_extruder_variant"
        | "extruder_variant_list" => has("Normal") || has("Big Traffic"),
        "extruder_type" => has("DirectDrive"),
        "enable_power_loss_recovery" | "enable_arc_fitting" => {
            is("1") || is("true") || is("TRUE") || is("0") || is("false") || is("FALSE")
        }
        "ensure_vertical_shell_thickness" => is("1") || is("0"),
        "ironing_angle" => has("-"),
        "draft_shield" => is("limited"),
        "sparse_infill_pattern"
        | "top_surface_pattern"
        | "bottom_surface_pattern"
        | "internal_solid_infill_pattern"
        | "ironing_pattern"
        | "support_ironing_pattern" => is("zig-zag"),
        "filament_map_mode" => is("Auto"),
        "filament_type" => has("ASA-Aero"),
        "wall_direction" => is("auto"),
        "top_one_wall_type" => !is("none"),
        "initial_layer_print_height"
        | "initial_layer_speed"
        | "internal_solid_infill_speed"
        | "top_surface_speed"
        | "support_interface_speed"
        | "outer_wall_speed"
        | "support_object_xy_distance" => has("%"),
        "bridge_fan_speed"
        | "chamber_temperatures"
        | "compatible_printers_condition_cummulative"
        | "compatible_prints_condition_cummulative"
        | "cooling"
        | "counterbole_hole_bridging"
        | "different_settings_to_system"
        | "enable_wipe_tower"
        | "extruder_clearance_max_radius"
        | "infill_extruder"
        | "inherits_cummulative"
        | "initial_layer_flow_ratio"
        | "ironing_direction"
        | "is_ixex"
        | "ixex_carriage_width_x"
        | "ixex_carriage_width_y"
        | "machine_switch_extruder_time"
        | "perimeter_extruder"
        | "prime_tower_extra_rib_length"
        | "prime_tower_fillet_wall"
        | "prime_tower_rib_wall"
        | "prime_tower_rib_width"
        | "rotate_solid_infill_direction"
        | "solid_infill_extruder"
        | "sparse_infill_anchor"
        | "sparse_infill_anchor_max"
        | "support_material_angle"
        | "support_material_enforce_layers"
        | "support_material_extruder"
        | "support_material_interface_extruder"
        | "thumbnail_size"
        | "timelapse_no_toolhead"
        | "tool_change_gcode"
        | "wipe_tower_brim_width"
        | "wipe_tower_extruder"
        | "wipe_tower_width"
        | "wiping_volume" => true,
        _ => false,
    }
}

impl ProjectSettingsRaw {
    /// `PrintConfigDef::handle_legacy` (`PrintConfig.cpp:8033`) runs within
    /// `set_deserialize` (`Config.cpp:577-579`) before binding each key and wire.
    /// String arrays run it with an empty wire, then with the joined members
    /// before substitution and decoding (`Config.cpp:1008-1058`).
    /// Cleared keys drop; arrays without a definition keep their original value.
    pub(crate) fn handle_legacy(&mut self) {
        let _ = self.handle_legacy_entries(true, None, false);
    }

    /// `Config.cpp:983-990` decodes scalar `coString` values and records
    /// per-entry substitutions immediately after `handle_legacy`, before a
    /// later key can replace the same target; a trailing backslash aborts.
    pub(crate) fn handle_legacy_load(&mut self) -> Vec<crate::ConfigSubstitution> {
        self.handle_legacy_entries(true, None, true)
    }

    /// `OrcaSlicer.cpp:3202-3223` edits bound bookkeeping without rebinding it.
    /// Only keys supplied by `overrides` run `handle_legacy` again.
    pub(crate) fn handle_legacy_after_merge(&mut self, overrides: &crate::ConfigOverrides) {
        if overrides.is_empty() {
            return;
        }
        let _ = self.handle_legacy_entries(
            overrides.contains_key("different_settings_to_system"),
            Some(overrides),
            false,
        );
    }

    /// Post-override normalization keeps direct CLI print options and
    /// previously loaded entries untouched (`Config.cpp:600-616,1873-1918`).
    pub(crate) fn handle_legacy_after_overrides(&mut self, overrides: &crate::ConfigOverrides) {
        if overrides.is_empty() {
            return;
        }
        let _ = self.handle_legacy_entries(true, Some(overrides), false);
    }

    fn handle_legacy_entries(
        &mut self,
        normalize_bookkeeping: bool,
        overrides: Option<&crate::ConfigOverrides>,
        decode_scalar_strings: bool,
    ) -> Vec<crate::ConfigSubstitution> {
        if !decode_scalar_strings
            && overrides.is_none()
            && normalize_bookkeeping
            && !self.load_interrupted()
        {
            let changed_keys: Vec<String> = self
                .0
                .iter()
                .filter(|(key, value)| may_change_legacy_entry(key, value))
                .map(|(key, _)| key.clone())
                .collect();
            if changed_keys.is_empty() {
                return Vec::new();
            }
            let entries: Vec<(String, RawConfigValue)> = changed_keys
                .into_iter()
                .filter_map(|key| self.0.remove(&key).map(|value| (key, value)))
                .collect();
            let derived = apply_legacy_changes(&mut self.0, entries);
            for (key, _) in derived {
                self.0
                    .insert(key.to_owned(), RawConfigValue::Text("1".to_owned()));
            }
            return Vec::new();
        }
        self.handle_legacy_full(normalize_bookkeeping, overrides, decode_scalar_strings)
    }

    fn handle_legacy_full(
        &mut self,
        normalize_bookkeeping: bool,
        overrides: Option<&crate::ConfigOverrides>,
        decode_scalar_strings: bool,
    ) -> Vec<crate::ConfigSubstitution> {
        let mut normalized = BTreeMap::new();
        let mut derived = Vec::new();
        let mut preserved = Vec::new();
        let mut substitutions = Vec::new();
        let mut interrupted = None;
        for (key, value) in std::mem::take(&mut self.0) {
            if overrides.is_some_and(|overrides| {
                !overrides.contains_key(&key) || overrides.cli_print_option_skips_legacy(&key)
            }) {
                preserved.push((key, value));
                continue;
            }
            if !self.load_interrupted()
                && let RawConfigValue::Text(token) = &value
                && let Some(assignment) = crate::options::legacy::handle_legacy_derived(&key, token)
            {
                derived.push(assignment);
            }
            if self.2 == Some(key.as_str()) && key == "different_settings_to_system" {
                normalized.insert(key, value);
                continue;
            }
            let normalized_entry = match value {
                value if !normalize_bookkeeping && key == "different_settings_to_system" => {
                    Some((key, value))
                }
                RawConfigValue::List(values)
                    if !(values.is_empty() && self.2 == Some(&key))
                        && crate::options::json_deserialize::is_string_array(&values) =>
                {
                    normalize_legacy_array(key, values)
                }
                RawConfigValue::Text(token) => normalize_legacy_scalar(key, token),
                other @ (RawConfigValue::Number(_) | RawConfigValue::Flag(_)) => {
                    normalize_legacy_non_string(key, other)
                }
                other => normalize_legacy_non_wire(key, other),
            };
            let Some((key, value)) = normalized_entry else {
                continue;
            };
            let (mut value, interrupted_at) = if decode_scalar_strings {
                decode_scalar_entry(&key, value)
            } else {
                (value, None)
            };
            if decode_scalar_strings
                && let Some(record) =
                    crate::options::json_deserialize::normalize_wire_entry(&key, &mut value)
            {
                substitutions.push(record);
            }
            normalized.insert(key, value);
            if let Some(definition_key) = interrupted_at {
                derived.clear();
                interrupted = Some(definition_key);
                break;
            }
        }
        normalized.extend(derived.into_iter().map(|(key, value)| {
            (
                key.to_owned(),
                RawConfigValue::Text(u8::from(value).to_string()),
            )
        }));
        normalized.extend(preserved);
        self.0 = normalized;
        if let Some(key) = interrupted {
            self.2 = Some(key);
        }
        substitutions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::registry::option_definitions;

    fn assert_fast_matches_full(key: &str, raw: RawConfigValue) {
        let mut fast = ProjectSettingsRaw::default();
        fast.insert(key.to_owned(), raw);
        let mut full = fast.clone();
        let fast_result = fast.handle_legacy_entries(true, None, false);
        let full_result = full.handle_legacy_full(true, None, false);
        assert_eq!(fast_result, full_result, "{key}");
        assert_eq!(fast.0, full.0, "{key}");
    }

    #[test]
    fn fast_path_matches_full_legacy_for_every_option_and_special_value() {
        let values = [
            "SuperTack Plate",
            "0",
            "1",
            "2",
            "normal",
            "tree",
            "hybrid(auto)",
            "none",
            "-1",
            "5%",
            "normal(manual)",
            "tree(manual)",
            "zig-zag",
            "auto",
            "limited",
            "Auto",
            "Auto For Flush",
            "ASA-Aero",
            "true",
            "TRUE",
            "false",
            "FALSE",
            "Normal",
            "Big Traffic",
            "DirectDrive",
            "rib",
            "enabled",
            "disabled",
            "ensure_all",
            "ensure_moderate",
            "0,90",
            "10%",
            "infill/inner wall/outer wall",
            "outer wall/inner wall/infill",
            "inner-outer-inner wall/infill",
            "",
        ];
        let mut samples: Vec<RawConfigValue> = values
            .iter()
            .flat_map(|value| {
                [
                    RawConfigValue::Text((*value).to_owned()),
                    RawConfigValue::List(vec![RawConfigValue::Text((*value).to_owned())]),
                    RawConfigValue::List(vec![
                        RawConfigValue::Text((*value).to_owned()),
                        RawConfigValue::Text((*value).to_owned()),
                    ]),
                ]
            })
            .collect();
        samples.extend([
            RawConfigValue::Null,
            RawConfigValue::List(Vec::new()),
            RawConfigValue::List(vec![RawConfigValue::Number(1.into())]),
            RawConfigValue::List(vec![RawConfigValue::Flag(true)]),
            RawConfigValue::Object(BTreeMap::new()),
        ]);
        for definition in option_definitions() {
            for raw in &samples {
                assert_fast_matches_full(definition.key, raw.clone());
            }
        }
    }
}
