//! Motion ability page (`Tab.cpp:7063-7122`).

use super::super::print_toggle::Toggle;
use crate::GCodeFlavor;

pub(super) fn run(t: &mut Toggle<'_>) {
    let flavor = if t.enum_is("gcode_flavor", "klipper") {
        GCodeFlavor::Klipper
    } else if t.enum_is("gcode_flavor", "reprapfirmware") {
        GCodeFlavor::RepRapFirmware
    } else if t.enum_is("gcode_flavor", "marlin2") {
        GCodeFlavor::MarlinFirmware
    } else {
        GCodeFlavor::MarlinLegacy
    };
    let marlin_legacy = flavor == GCodeFlavor::MarlinLegacy;
    let marlin_firmware = flavor == GCodeFlavor::MarlinFirmware;
    let reprap_firmware = flavor == GCodeFlavor::RepRapFirmware;
    let junction_zero = t
        .token("machine_max_junction_deviation")
        .split(',')
        .all(|value| {
            let value = value.trim();
            value.is_empty() || value.parse::<f64>().is_ok_and(|value| value == 0.0)
        });
    let enable_jerk = !marlin_firmware || junction_zero;
    let emittable = marlin_legacy || marlin_firmware || reprap_firmware;
    let emit_machine_limits = t.boolean("emit_machine_limits_to_gcode");
    let resonance = t.boolean("resonance_avoidance");
    let input_shaping_compatible = marlin_firmware || reprap_firmware;
    let input_shaping_emit = t.boolean("input_shaping_emit");
    let input_shaping_enabled =
        input_shaping_compatible && emit_machine_limits && input_shaping_emit;
    let shaper_values = crate::input_shaper_type_names(flavor, true);
    let current_shaper = t.token("input_shaping_type").to_owned();
    if !shaper_values.contains(&current_shaper)
        && let Some(first) = shaper_values.first()
        && let Ok(value) = crate::encode_config_value_by_key(
            "input_shaping_type",
            &serde_json::to_string(first).expect("shaper type JSON"),
        )
    {
        t.set_if_changed(
            "input_shaping_type",
            &value,
            crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue::Enum(
                first.clone(),
            ),
        );
    }
    limits(t, flavor, enable_jerk, emittable, resonance);
    input_shaping(
        t,
        input_shaping_compatible,
        input_shaping_enabled,
        emit_machine_limits,
        reprap_firmware,
        shaper_values,
    );
}

fn limits(
    t: &mut Toggle<'_>,
    flavor: GCodeFlavor,
    enable_jerk: bool,
    emittable: bool,
    resonance: bool,
) {
    let marlin_legacy = flavor == GCodeFlavor::MarlinLegacy;
    let marlin_firmware = flavor == GCodeFlavor::MarlinFirmware;
    let klipper = flavor == GCodeFlavor::Klipper;
    t.field(
        "machine_max_acceleration_travel",
        !marlin_legacy && !klipper,
        0,
        "Travel acceleration limits are unavailable for the Marlin legacy and Klipper G-code flavors.",
    );
    t.field(
        "machine_max_junction_deviation",
        marlin_firmware,
        0,
        "This setting requires the Marlin firmware G-code flavor.",
    );
    for key in [
        "machine_max_jerk_x",
        "machine_max_jerk_y",
        "machine_max_jerk_z",
        "machine_max_jerk_e",
    ] {
        t.field(
            key,
            enable_jerk,
            0,
            "Jerk limits are unavailable while Marlin uses nonzero junction deviation.",
        );
    }
    t.field(
        "emit_machine_limits_to_gcode",
        emittable,
        -1,
        "Emitting machine limits requires the Marlin legacy, Marlin or RepRapFirmware G-code flavor.",
    );
    let reason = "Enable resonance avoidance to edit its speed range.";
    t.field("min_resonance_avoidance_speed", resonance, -1, reason);
    t.field("max_resonance_avoidance_speed", resonance, -1, reason);
}

fn input_shaping(
    t: &mut Toggle<'_>,
    compatible: bool,
    enabled: bool,
    emit_machine_limits: bool,
    reprap_firmware: bool,
    shaper_values: Vec<String>,
) {
    let visible_reason =
        "This input shaping setting requires the Marlin or RepRapFirmware G-code flavor.";
    for key in [
        "input_shaping_emit",
        "input_shaping_type",
        "input_shaping_freq_x",
        "input_shaping_freq_y",
        "input_shaping_damp_x",
        "input_shaping_damp_y",
    ] {
        t.line(key, compatible, -1, visible_reason);
        if key == "input_shaping_type" {
            t.values("input_shaping_type", shaper_values.clone());
        }
    }
    if !compatible {
        return;
    }
    t.field(
        "input_shaping_emit",
        emit_machine_limits,
        -1,
        "Enable emitting machine limits to G-code to emit input shaping settings.",
    );
    let reason = "Enable emitting machine limits and input shaping to G-code to edit this setting.";
    let y_reason = "Enable emitting machine limits and input shaping to G-code with the Marlin firmware G-code flavor to edit separate Y-axis values.";
    for (key, y_axis) in [
        ("input_shaping_type", false),
        ("input_shaping_freq_x", false),
        ("input_shaping_freq_y", true),
        ("input_shaping_damp_x", false),
        ("input_shaping_damp_y", true),
    ] {
        t.field(
            key,
            enabled && !(y_axis && reprap_firmware),
            -1,
            if y_axis { y_reason } else { reason },
        );
        if key == "input_shaping_type" {
            t.values("input_shaping_type", shaper_values.clone());
        }
    }
}
