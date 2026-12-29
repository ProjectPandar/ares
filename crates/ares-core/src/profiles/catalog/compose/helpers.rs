use crate::{
    options::FilamentOptions,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// OrcaSlicer.cpp:710-728, `load_default_gcodes_to_config(TYPE_FILAMENT)`:
/// resize empty start/end G-code vectors in both raw and merged filament options.
pub(super) fn resize_empty_filament_gcodes(
    raw: &mut ProjectSettingsRaw,
    filament: &mut FilamentOptions,
) {
    for (key, gcodes) in [
        (
            "filament_start_gcode",
            &mut filament.gcode.filament_start_gcode.0,
        ),
        (
            "filament_end_gcode",
            &mut filament.gcode.filament_end_gcode.0,
        ),
    ] {
        let empty = match raw.get(key).unwrap() {
            RawConfigValue::Text(token) => matches!(
                crate::options::json_deserialize::decode(crate::OptionValueKind::Strings, token)
                    .unwrap(),
                RawConfigValue::List(values) if values.is_empty()
            ),
            RawConfigValue::List(values) => values.is_empty(),
            _ => unreachable!("loaded filament G-code is a string vector"),
        };
        if !empty {
            continue;
        }
        gcodes.resize(1, String::new());
        raw.insert_strings(key, gcodes);
    }
}

/// `option(key, true)` with the option default (`Config.hpp` create path):
/// absent keys are created from the registry default, present keys stay.
/// Every inserted value is the registered `OptionDefinition::default_value`.
pub(super) fn insert_default_options(raw: &mut ProjectSettingsRaw, keys: &[&str]) {
    for &key in keys {
        if !raw.contains_key(key)
            && let Some(definition) = crate::option_definition(key)
        {
            raw.insert(
                definition.key.to_owned(),
                RawConfigValue::Text(definition.default_value.to_owned()),
            );
        }
    }
}
