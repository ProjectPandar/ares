use crate::DynamicPrintConfig;

use super::material;
use super::session::FilamentSession;
use super::value;

const IRONING_SPACING_MIN: f64 = 0.05;

fn temperature_range(config: &DynamicPrintConfig, variant: usize) -> Option<(i64, i64)> {
    let has_low = config.token("nozzle_temperature_range_low").is_some();
    let has_high = config.token("nozzle_temperature_range_high").is_some();
    (has_low && has_high).then(|| {
        (
            value::int_at(config, "nozzle_temperature_range_low", variant),
            value::int_at(config, "nozzle_temperature_range_high", variant),
        )
    })
}

fn check_nozzle_recommended_temperature_range(
    session: &mut FilamentSession<'_, '_, '_>,
    variant: usize,
) {
    let Some((range_low, range_high)) = temperature_range(session.config, variant) else {
        return;
    };
    let mut filament_type = if session.config.token("filament_type").is_some() {
        value::text_at(session.config, "filament_type", 0)
    } else {
        String::new()
    };
    let (min_recommended, max_recommended) = match material::lookup(&filament_type) {
        Some((min, max, _, _)) => (i64::from(min), i64::from(max)),
        None => {
            filament_type = "Unknown".to_owned();
            (190, 300)
        }
    };
    let mut text = String::new();
    if range_low < min_recommended {
        text.push_str(&format!(
            "A minimum temperature above {min_recommended}\u{2103} is recommended for {filament_type}.\n"
        ));
    }
    if range_high > max_recommended {
        text.push_str(&format!(
            "A maximum temperature below {max_recommended}\u{2103} is recommended for {filament_type}.\n"
        ));
    }
    if range_low > range_high {
        text.push_str("The recommended minimum temperature cannot be higher than the recommended maximum temperature.\n");
    }
    if !text.is_empty() {
        text.push_str("Please check.\n");
        session.ask_ok(text, Vec::new());
    }
}

fn check_nozzle_temperature_range(
    session: &mut FilamentSession<'_, '_, '_>,
    key: &str,
    variant: usize,
) {
    let Some((range_low, range_high)) = temperature_range(session.config, variant) else {
        return;
    };
    if session.config.token(key).is_none() {
        return;
    }
    let temperature = value::int_at(session.config, key, variant);
    if temperature < range_low || temperature > range_high {
        let text = format!(
            "The nozzle may become clogged when the temperature is out of the recommended range.\nPlease make sure whether to use this temperature to print.\n\nThe recommended nozzle temperature for this filament type is [{range_low}, {range_high}] degrees Celsius."
        );
        session.ask_ok(text, Vec::new());
    }
}

fn check_adaptive_pressure_advance_model(
    session: &mut FilamentSession<'_, '_, '_>,
    variant: usize,
) {
    if session
        .config
        .token("adaptive_pressure_advance_model")
        .is_none()
    {
        return;
    }
    let model = match session.config.option("adaptive_pressure_advance_model") {
        crate::project_slice::gcode_emit::wipe_tower::estimate::config::ConfigValue::Strings(
            values,
        ) => values
            .get(variant)
            .or_else(|| values.first())
            .cloned()
            .unwrap_or_default(),
        _ => return,
    };
    if model.is_empty() {
        return;
    }
    if let Err(error) =
        crate::project_slice::gcode_emit::adaptive_pa::validation::validate_adaptive_pa_model(
            &model,
        )
    {
        session.ask_ok(
            format!("Adaptive Pressure Advance model validation failed:\n{error}"),
            Vec::new(),
        );
    }
}

fn check_chamber_temperature(session: &mut FilamentSession<'_, '_, '_>) {
    if !session.facts.printer.support_chamber_temp_control
        || session.config.token("chamber_temperature").is_none()
    {
        return;
    }
    let filament_type = value::text_at(session.config, "filament_type", 0);
    let Some((_, _, _, chamber_max)) = material::lookup(&filament_type) else {
        return;
    };
    if i64::from(chamber_max) < value::int_at(session.config, "chamber_temperature", 0) {
        session.ask_ok(
            format!(
                "Current chamber temperature is higher than the material's safe temperature; this may result in material softening and nozzle clogs. The maximum safe temperature for the material is {chamber_max}"
            ),
            Vec::new(),
        );
    }
}

fn check_chamber_minimal_temperature(session: &mut FilamentSession<'_, '_, '_>) {
    if session
        .config
        .token("chamber_minimal_temperature")
        .is_none()
        || session.config.token("chamber_temperature").is_none()
    {
        return;
    }
    let minimal = value::int_at(session.config, "chamber_minimal_temperature", 0);
    let target = value::int_at(session.config, "chamber_temperature", 0);
    if minimal > target {
        let token = value::encode_ints("chamber_minimal_temperature", &[target]);
        session.ask_ok(
            format!(
                "The minimal chamber temperature ({minimal}\u{2103}) is higher than the target chamber temperature ({target}\u{2103}). The minimal value is the threshold at which printing starts while the chamber keeps heating toward the target, so it should not exceed it. It will be clamped to the target."
            ),
            vec![("chamber_minimal_temperature", token)],
        );
    }
}

pub(super) fn check_filament_max_volumetric_speed(session: &mut FilamentSession<'_, '_, '_>) {
    let speed = if session
        .config
        .token("filament_max_volumetric_speed")
        .is_some()
    {
        value::float_at(session.config, "filament_max_volumetric_speed", 0)
    } else {
        0.5
    };
    if speed < 0.5 {
        let token = value::encode_floats("filament_max_volumetric_speed", &[0.5]);
        session.ask_ok(
            "Too small max volumetric speed.\nValue was reset to 0.5".to_owned(),
            vec![("filament_max_volumetric_speed", token)],
        );
    }
}

pub(super) fn check_filament_ironing_spacing(session: &mut FilamentSession<'_, '_, '_>) {
    if session.config.token("filament_ironing_spacing").is_none() {
        return;
    }
    let mut values = value::float_vector(session.config, "filament_ironing_spacing");
    let mut reset = false;
    for value in &mut values {
        if let Some(spacing) = value
            && *spacing < IRONING_SPACING_MIN
        {
            *spacing = 0.1;
            reset = true;
        }
    }
    if !reset {
        return;
    }
    let token = value::encode_nullable_floats("filament_ironing_spacing", &values);
    session.ask_ok(
        "Ironing spacing too small\nIt has been reset to 0.1".to_owned(),
        vec![("filament_ironing_spacing", token)],
    );
}

pub(super) fn run_pre_checks(session: &mut FilamentSession<'_, '_, '_>, opt_key: &str) {
    let variant = value::variant_index(session.facts);
    let base = opt_key.split('#').next().unwrap_or(opt_key);
    if base == "nozzle_temperature_range_low" || base == "nozzle_temperature_range_high" {
        check_nozzle_recommended_temperature_range(session, variant);
    }
    if base == "adaptive_pressure_advance_model" {
        check_adaptive_pressure_advance_model(session, variant);
    }
    if opt_key == "chamber_temperature" {
        check_chamber_temperature(session);
        check_chamber_minimal_temperature(session);
    } else if opt_key == "chamber_minimal_temperature" {
        check_chamber_minimal_temperature(session);
    }
    if base == "nozzle_temperature" {
        check_nozzle_temperature_range(session, "nozzle_temperature", variant);
    } else if base == "nozzle_temperature_initial_layer" {
        check_nozzle_temperature_range(session, "nozzle_temperature_initial_layer", variant);
    }
}

pub(super) fn check_filament_long_retractions_when_cut(session: &mut FilamentSession<'_, '_, '_>) {
    if !value::bool_at(session.config, "filament_long_retractions_when_cut", 0) {
        return;
    }
    session.ask_ok(
        "Experimental feature: Retracting and cutting off the filament at a greater distance during filament changes to minimize flush. Although it can notably reduce flush, it may also elevate the risk of nozzle clogs or other printing complications. Please use with the latest printer firmware.".to_owned(),
        Vec::new(),
    );
}

pub(super) fn run_update_checks(session: &mut FilamentSession<'_, '_, '_>) {
    check_filament_max_volumetric_speed(session);
    check_filament_ironing_spacing(session);
}
