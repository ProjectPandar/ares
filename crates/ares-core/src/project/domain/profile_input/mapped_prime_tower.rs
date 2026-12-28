use crate::{
    ProjectSettings,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

pub(super) fn disable_after_mapping(
    raw: &mut ProjectSettingsRaw,
    settings: &ProjectSettings,
    overrides: &crate::ConfigOverrides,
    enable_timelapse: bool,
) -> bool {
    let single_preset_mapping = settings
        .project
        .preset
        .filament_settings_id
        .0
        .first()
        .is_some_and(|first| {
            settings
                .project
                .preset
                .filament_settings_id
                .0
                .iter()
                .all(|name| name == first)
        });
    let smooth_timelapse = enable_timelapse
        && matches!(raw.get("timelapse_type"), Some(RawConfigValue::Text(value)) if value == "1");
    let mixed = raw.get("filament_is_mixed").is_some_and(|value| {
        (0..value.len()).any(|index| {
            matches!(
                value
                    .element(index)
                    .and_then(RawConfigValue::token)
                    .as_deref(),
                Some("1" | "true")
            )
        })
    });
    if !single_preset_mapping || smooth_timelapse || mixed {
        return false;
    }

    let distinct_cli_colours = overrides.tokens("filament_colour").is_some_and(|colours| {
        colours
            .iter()
            .filter(|colour| !colour.is_empty())
            .any(|colour| {
                colours
                    .iter()
                    .filter(|candidate| !candidate.is_empty())
                    .any(|candidate| candidate != colour)
            })
    });
    if distinct_cli_colours {
        return false;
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
    true
}
