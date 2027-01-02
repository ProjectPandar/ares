//! `update_input_shaper_menu`, `TabPrinter::update_fff` belt sync and the
//! `toggle_options` value changes (`Tab.cpp:6688-6748, 6882-6944, 7022-7044,
//! 7219-7251`).

use super::super::session::{DialogAnswer, DialogButtons, DialogSpec, PairFactory, Session};
use super::{apply_bool, apply_float, apply_raw, bool_at, float_at};
use crate::GCodeFlavor;
use crate::config_rules::{ConfigRuleFacts, PrinterRulePage};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue;

fn flavor(session: &Session<'_>) -> GCodeFlavor {
    if session.enum_is("gcode_flavor", "klipper") {
        GCodeFlavor::Klipper
    } else if session.enum_is("gcode_flavor", "reprapfirmware") {
        GCodeFlavor::RepRapFirmware
    } else if session.enum_is("gcode_flavor", "marlin2") {
        GCodeFlavor::MarlinFirmware
    } else {
        GCodeFlavor::MarlinLegacy
    }
}

pub(super) fn reset_input_shaper(session: &mut Session<'_>) {
    let allowed = crate::input_shaper_type_names(flavor(session), true);
    if allowed
        .iter()
        .any(|name| session.enum_is("input_shaping_type", name))
    {
        return;
    }
    if let Some(first) = allowed.first() {
        apply_raw(session, "input_shaping_type", first);
    }
}

pub(super) fn belt_update(session: &mut Session<'_>) {
    let previous_silent = session.silent_message;
    session.silent_message = true;
    belt_update_inner(session);
    session.silent_message = previous_silent;
}

fn belt_update_inner(session: &mut Session<'_>) {
    let belt = session.boolean("belt_printer");
    if belt {
        let (tilt_x, tilt_y) = if session.enum_is("belt_slice_rotation", "x") {
            (session.float("belt_slice_rotation_angle").abs(), 0.0)
        } else if session.enum_is("belt_slice_rotation", "y") {
            (0.0, session.float("belt_slice_rotation_angle").abs())
        } else {
            (0.0, 0.0)
        };
        if session.float("build_plate_tilt_x") != tilt_x {
            apply_float(session, "build_plate_tilt_x", tilt_x);
        }
        if session.float("build_plate_tilt_y") != tilt_y {
            apply_float(session, "build_plate_tilt_y", tilt_y);
        }
        session.state.belt_synced_tilt_x = tilt_x;
        session.state.belt_synced_tilt_y = tilt_y;
    } else if session.state.was_belt_printer {
        if session.float("build_plate_tilt_x") == session.state.belt_synced_tilt_x {
            apply_float(session, "build_plate_tilt_x", 0.0);
        }
        if session.float("build_plate_tilt_y") == session.state.belt_synced_tilt_y {
            apply_float(session, "build_plate_tilt_y", 0.0);
        }
    }
    session.state.was_belt_printer = belt;
}

pub(super) fn before_fields(session: &mut Session<'_>, page: crate::config_rules::PrinterRulePage) {
    match page {
        PrinterRulePage::Multimaterial => multimaterial(session),
        PrinterRulePage::MotionAbility => reset_input_shaper(session),
        _ => {}
    }
}

pub(super) fn after_fields(
    session: &mut Session<'_>,
    facts: &ConfigRuleFacts,
    page: crate::config_rules::PrinterRulePage,
) {
    if page == PrinterRulePage::Extruder {
        extruder(session, facts);
    }
}

fn multimaterial(session: &mut Session<'_>) {
    if !session.boolean("single_extruder_multi_material")
        && session.boolean("manual_filament_change")
    {
        apply_bool(session, "manual_filament_change", false);
    }
    if session.boolean("is_imex") && session.int("imex_gantry_count").max(1) == 1 {
        let normalized = if session.enum_is("imex_tool_layout", "rear-left") {
            Some("front-left")
        } else if session.enum_is("imex_tool_layout", "rear-right") {
            Some("front-right")
        } else {
            None
        };
        if let Some(normalized) = normalized {
            apply_raw(session, "imex_tool_layout", normalized);
        }
    }
}

fn extruder(session: &mut Session<'_>, facts: &ConfigRuleFacts) {
    let variant = facts.variant_index.max(0) as usize;
    let wipe = bool_at(session, "wipe", variant);
    let before = float_at(session, "retract_before_wipe", variant);
    if !(session.boolean("use_firmware_retraction") && wipe && before < 100.0) {
        return;
    }
    let wipe_values: Vec<bool> = match session.config.option("wipe") {
        ConfigValue::Bools(values) => values.into_iter().map(|_| false).collect(),
        _ => Vec::new(),
    };
    let before_values: Vec<f64> = match session.config.option("retract_before_wipe") {
        ConfigValue::Floats(values) => values.into_iter().map(|_| 100.0).collect(),
        _ => Vec::new(),
    };
    let yes_pairs = vec![
        (
            "wipe",
            crate::options::encode_config_value_by_key(
                "wipe",
                &serde_json::to_string(&wipe_values).expect("bools JSON"),
            )
            .expect("wipe token"),
            ConfigValue::Bools(wipe_values),
        ),
        (
            "retract_before_wipe",
            crate::options::encode_config_value_by_key(
                "retract_before_wipe",
                &serde_json::to_string(&before_values).expect("floats JSON"),
            )
            .expect("retract_before_wipe token"),
            ConfigValue::Floats(before_values),
        ),
    ];
    let no_pairs = vec![PairFactory::bool("use_firmware_retraction", false)];
    session.dialog_guard = true;
    session.ask(
        DialogSpec {
            text: "The Retract before wipe option could be only 100% when using the Firmware Retraction mode.\n\nShall I set it to 100% in order to enable Firmware Retraction?".to_owned(),
            title: "Firmware Retraction",
            buttons: DialogButtons::YesNo,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
            apply_guard: true,
        },
        vec![
            (DialogAnswer::Yes, yes_pairs),
            (DialogAnswer::No, no_pairs.clone()),
            (DialogAnswer::Ok, no_pairs.clone()),
            (DialogAnswer::Cancel, no_pairs),
        ],
        None,
    );
    session.dialog_guard = false;
}
