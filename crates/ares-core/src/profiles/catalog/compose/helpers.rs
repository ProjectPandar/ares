use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

use crate::options::FilamentOptions;
use crate::profiles::{
    ProfileFragment, ProfileKind,
    catalog::ProfileDocument,
    fragment::{CliPresetOverlay, payload::ProfilePayload},
};

/// `OrcaSlicer.cpp:546` gcodes key set created on the machine config by
/// `load_default_gcodes_to_config` (`:548-586`).
pub(super) const PRINTER_GCODE_KEYS: [&str; 10] = [
    "change_filament_gcode",
    "layer_change_gcode",
    "machine_end_gcode",
    "machine_pause_gcode",
    "machine_start_gcode",
    "template_custom_gcode",
    "printing_by_object_gcode",
    "before_layer_change_gcode",
    "time_lapse_gcode",
    "wrapping_detection_gcode",
];

/// `OrcaSlicer.cpp:587-606` filament keys resized to one empty slot.
pub(super) const FILAMENT_GCODE_KEYS: [&str; 2] = ["filament_start_gcode", "filament_end_gcode"];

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

/// An unsaved edit lies on the loaded preset (`Preset.hpp:765`): `handle_legacy` already ran on the
/// file's own names, and the parents stay in the chain.
pub(super) fn apply_edit(document: &mut ProfileDocument, overrides: &crate::ConfigOverrides) {
    if !document.legacy_normalized {
        let mut own = ProjectSettingsRaw::default();
        own.extend(std::mem::take(&mut document.fields));
        own.handle_legacy();
        document.fields = own.into_entries();
        document.legacy_normalized = true;
    }
    for (key, value) in overrides.raw_entries() {
        document.fields.insert(key.clone(), value.clone());
    }
    document.preserve_default_thumbnails &= !overrides.contains_key("thumbnails");
    document.source_label.clear();
}

pub(super) fn filter_applied(kind: ProfileKind, authored: &mut ProjectSettingsRaw) {
    let drop_keys: Vec<String> = authored
        .entries()
        .map(|(key, _)| key.clone())
        .filter(|key| !super::super::raw::applies(kind, key))
        .collect();
    for key in drop_keys {
        authored.remove(&key);
    }
}

pub(super) fn apply_thumbnail_override(
    layer: &ProfileDocument,
    fragment: &ProfileFragment,
    cli_overlay: Option<&CliPresetOverlay>,
    authored: &mut ProjectSettingsRaw,
) {
    if !layer.fields.contains_key("thumbnails") {
        return;
    }
    let thumbnails = match fragment.payload() {
        ProfilePayload::Machine {
            options: printer, ..
        } => printer.present_thumbnails(),
        _ => cli_overlay.and_then(|overlay| overlay.printer.present_thumbnails()),
    };
    if let Some(thumbnails) = thumbnails {
        authored.insert(
            "thumbnails".to_owned(),
            RawConfigValue::Text(thumbnails.to_owned()),
        );
    }
}
