use crate::{
    ProjectSettings,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// `OrcaSlicer.cpp:2531-2535,3874-3891,4303-4342` decisions for the CLI
/// one-loaded-filament mapping rule. The diagnostics renderer uses the same
/// outcome as the mutation below.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct MappingOutcome {
    pub initial_mapping: bool,
    pub only_one_colour: Option<usize>,
    pub smooth_timelapse: bool,
    pub single_filament: bool,
}

pub(crate) fn disable_after_mapping(
    raw: &mut ProjectSettingsRaw,
    settings: &ProjectSettings,
    overrides: &crate::ConfigOverrides,
    enable_timelapse: bool,
    (bbl_family, load_names, legacy_wrapping): (
        bool,
        Option<&crate::project_slice::compatibility::LoadedPresetNames>,
        bool,
    ),
) -> MappingOutcome {
    let mapping = bbl_family
        && load_names.is_some_and(|names| {
            !names.loaded_filament_names.is_empty()
                && names
                    .loaded_filament_names
                    .iter()
                    .all(|name| name == &names.loaded_filament_names[0])
        });
    if !mapping {
        return MappingOutcome::default();
    }
    let distinct_cli_colours = overrides.tokens("filament_colour").map(|colours| {
        colours
            .iter()
            .filter(|colour| !colour.is_empty())
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>()
    });
    let only_one_colour = distinct_cli_colours
        .as_ref()
        .filter(|colours| colours.len() <= 1)
        .map(|colours| colours.len());
    let mut outcome = MappingOutcome {
        initial_mapping: true,
        only_one_colour,
        ..Default::default()
    };
    if distinct_cli_colours.is_some_and(|colours| colours.len() > 1) {
        return outcome;
    }
    let wrapping_detection = !legacy_wrapping
        && overrides
            .tokens("enable_wrapping_detection")
            .and_then(|tokens| tokens.last().map(String::as_str))
            .map_or_else(
                || {
                    raw.get("enable_wrapping_detection").map_or(
                        settings.process.gcode.enable_wrapping_detection.0,
                        |value| {
                            let token = value.token().unwrap_or_default();
                            matches!(token.trim(), "1" | "true")
                        },
                    )
                },
                |token| matches!(token.trim(), "1" | "true"),
            );
    let wrapping_area = raw.get("wrapping_exclude_area").map_or(
        !settings.printer.gcode.wrapping_exclude_area.0.is_empty(),
        |value| value.len() > 0,
    );
    if wrapping_detection && wrapping_area {
        return outcome;
    }
    let mixed = raw_mixed(raw)
        || overrides
            .tokens("filament_is_mixed")
            .is_some_and(|slots| slots.iter().any(|slot| matches!(slot.trim(), "1" | "true")));
    if mixed {
        return outcome;
    }
    let smooth_timelapse = enable_timelapse
        && matches!(raw.get("timelapse_type"), Some(RawConfigValue::Text(value)) if value == "1");
    if smooth_timelapse {
        outcome.smooth_timelapse = true;
        return outcome;
    }

    // OrcaSlicer.cpp:4323-4342 runs after CLI override bookkeeping (:4138-4221).
    raw.insert(
        "enable_prime_tower".to_owned(),
        RawConfigValue::Text("0".to_owned()),
    );
    let RawConfigValue::List(mut columns) =
        raw.get("different_settings_to_system").unwrap().clone()
    else {
        unreachable!("profile overlay constructs vector dirty columns")
    };
    let column = columns[0].token().unwrap();
    let keys = crate::options::unescape_strings_cstyle(&column).unwrap();
    if !keys.iter().any(|key| key == "enable_prime_tower") {
        columns[0] = RawConfigValue::Text(if column.is_empty() {
            "enable_prime_tower".to_owned()
        } else {
            format!("{column};enable_prime_tower")
        });
        raw.insert(
            "different_settings_to_system".to_owned(),
            RawConfigValue::List(columns),
        );
    }
    outcome.single_filament = true;
    outcome
}

fn raw_mixed(raw: &ProjectSettingsRaw) -> bool {
    raw.get("filament_is_mixed").is_some_and(|value| {
        (0..value.len()).any(|index| {
            matches!(
                value
                    .element(index)
                    .and_then(RawConfigValue::token)
                    .as_deref(),
                Some("1" | "true")
            )
        })
    })
}
