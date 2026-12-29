use super::{Toggle, value};

pub(super) fn allowed_shapers(flavor: &str) -> &'static [&'static str] {
    match flavor {
        "klipper" => &[
            "Default", "ZV", "MZV", "ZVD", "EI", "2HUMP_EI", "3HUMP_EI", "Disable",
        ],
        "reprapfirmware" => &[
            "Default", "MZV", "ZVD", "ZVDD", "ZVDDD", "EI2", "EI3", "DAA", "Disable",
        ],
        "marlin2" => &["ZV", "Disable"],
        _ => &["Default", "Disable"],
    }
}

pub(super) fn update_input_shaper(t: &mut Toggle<'_>, flavor: &str) {
    let allowed = allowed_shapers(flavor);
    let current = t.enum_text("input_shaping_type");
    if !allowed.contains(&current.as_str()) {
        t.reload_silent(|config| {
            value::set_token(config, "input_shaping_type", allowed[0]);
        });
    }
}

pub(super) fn run(t: &mut Toggle<'_>) {
    let flavor = t.enum_text("gcode_flavor");
    update_input_shaper(t, &flavor);
    let marlin_legacy = flavor == "marlin";
    let marlin_firmware = flavor == "marlin2";
    let klipper = flavor == "klipper";
    let reprap = flavor == "reprapfirmware";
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
    let enable_jerk = if marlin_firmware {
        match t.config.option("machine_max_junction_deviation") {
            crate::project_slice::gcode_emit::wipe_tower::estimate::config::ConfigValue::Floats(
                values,
            ) => values.iter().all(|value| *value == 0.0),
            _ => true,
        }
    } else {
        true
    };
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
    let emittable = marlin_legacy || marlin_firmware || reprap;
    t.field(
        "emit_machine_limits_to_gcode",
        emittable,
        -1,
        "Emitting machine limits requires the Marlin legacy, Marlin or RepRapFirmware G-code flavor.",
    );
    let resonance = t.bool("resonance_avoidance", 0);
    t.field(
        "min_resonance_avoidance_speed",
        resonance,
        -1,
        "Enable resonance avoidance to edit its speed range.",
    );
    t.field(
        "max_resonance_avoidance_speed",
        resonance,
        -1,
        "Enable resonance avoidance to edit its speed range.",
    );
    let input_shaping = marlin_firmware || reprap;
    for key in [
        "input_shaping_emit",
        "input_shaping_type",
        "input_shaping_freq_x",
        "input_shaping_freq_y",
        "input_shaping_damp_x",
        "input_shaping_damp_y",
    ] {
        t.line(
            key,
            input_shaping,
            -1,
            "This input shaping setting requires the Marlin or RepRapFirmware G-code flavor.",
        );
    }
    if input_shaping {
        let emit_limits = t.bool("emit_machine_limits_to_gcode", 0);
        t.field(
            "input_shaping_emit",
            emit_limits,
            -1,
            "Enable emitting machine limits to G-code to emit input shaping settings.",
        );
        let emit = emit_limits && t.bool("input_shaping_emit", 0);
        let reason =
            "Enable emitting machine limits and input shaping to G-code to edit this setting.";
        let y_reason = "Enable emitting machine limits and input shaping to G-code with the Marlin firmware G-code flavor to edit separate Y-axis values.";
        t.field("input_shaping_type", emit, -1, reason);
        t.field("input_shaping_freq_x", emit, -1, reason);
        t.field("input_shaping_freq_y", emit && !reprap, -1, y_reason);
        t.field("input_shaping_damp_x", emit, -1, reason);
        t.field("input_shaping_damp_y", emit && !reprap, -1, y_reason);
    }
}
