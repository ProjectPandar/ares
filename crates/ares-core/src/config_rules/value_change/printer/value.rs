//! Printer branches of `TabPrinter::on_value_change` and `Tab::on_value_change`
//! (`Tab.cpp:2125-2192, 2231-2253, 2575-2656, 7128-7185`).

use super::super::session::{
    DialogAnswer, DialogButtons, DialogMessage, DialogSpec, PairFactory, Session,
};
use super::{
    apply_bool, apply_floats, apply_raw, apply_strings, extruder_count, float_at, strings,
};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue;

pub(super) fn on_value_change(session: &mut Session<'_>, opt_key: &str) {
    let (base, hash_index) = match opt_key.split_once('#') {
        Some((base, index)) => (base, index.parse::<usize>().ok()),
        None => (opt_key, None),
    };
    let variant = session.facts.variant_index.max(0) as usize;
    let index = hash_index.unwrap_or(variant);
    if base == "retract_before_wipe" || base == "retract_after_wipe" {
        wipe_change(session, base, index);
    }
    if base == "bed_exclude_area" && bed_exclude_area_change(session) {
        return;
    }
    if base == "gcode_flavor" {
        super::toggle::reset_input_shaper(session);
    }
    if base == "bed_exclude_volume_mode"
        && session.enum_is("bed_exclude_volume_mode", "per_extruder")
    {
        bed_exclude_volume_mode_change(session);
    }
    if base == "single_extruder_multi_material"
        && !session.boolean("single_extruder_multi_material")
    {
        apply_bool(session, "purge_in_prime_tower", false);
    }
    if base == "parallel_printheads_count" || base == "parallel_printheads_bed_exclude_areas" {
        parallel_printheads_change(session);
    }
    let nozzle_count = match session.config.option("nozzle_diameter") {
        ConfigValue::Floats(values) => values.len().max(1),
        _ => 1,
    };
    if base == "single_extruder_multi_material"
        && session.boolean("single_extruder_multi_material")
        && extruder_count(session) > 1
    {
        crate::config_rules::printer::set_num_extruders(session.config, 1);
    }
    if base == "long_retractions_when_cut"
        && bool_value_at(session, "long_retractions_when_cut", index)
    {
        session.ask(
            DialogSpec {
                text: "Experimental feature: Retracting and cutting off the filament at a greater distance during filament changes to minimize flush. Although it can notably reduce flush, it may also elevate the risk of nozzle clogs or other printing complications.".to_owned(),
                title: "",
                buttons: DialogButtons::Ok,
                ok_label: None,
                yes_label: None,
                no_label: None,
                dsa: false,
                apply_guard: false,
            },
            vec![(DialogAnswer::Ok, Vec::new())],
            None,
        );
    }
    if nozzle_count > 1 && session.facts.is_bbl_printer {
        layer_height_change(session, base, index);
    }
    pellet_change(session, base);
}

fn wipe_change(session: &mut Session<'_>, base: &str, index: usize) {
    let raw_before = float_at(session, "retract_before_wipe", index);
    let raw_after = float_at(session, "retract_after_wipe", index);
    let incoming = if base == "retract_before_wipe" {
        raw_before
    } else {
        raw_after
    };
    let before = if base == "retract_before_wipe" && !incoming.is_nan() {
        incoming.clamp(0.0, 100.0)
    } else {
        raw_before.clamp(0.0, 100.0)
    };
    let after = if base == "retract_after_wipe" && !incoming.is_nan() {
        incoming.clamp(0.0, 100.0)
    } else {
        raw_after.clamp(0.0, 100.0)
    };
    if base == "retract_before_wipe" && before != incoming {
        set_percent_at(session, "retract_before_wipe", index, before);
    } else if base == "retract_after_wipe" && after != incoming {
        set_percent_at(session, "retract_after_wipe", index, after);
    }
    if after > 100.0 - before {
        set_percent_at(session, "retract_after_wipe", index, 100.0 - before);
    }
}

fn set_percent_at(session: &mut Session<'_>, key: &'static str, index: usize, value: f64) {
    let mut values = match session.config.option(key) {
        ConfigValue::Floats(values) => values,
        _ => Vec::new(),
    };
    if index >= values.len() {
        values.resize(index + 1, 0.0);
    }
    values[index] = value;
    apply_floats(session, key, &values);
}

fn bed_exclude_area_change(session: &mut Session<'_>) -> bool {
    let definition = session.token("bed_exclude_area").to_owned();
    if !crate::bed_exclusion::is_bed_exclusion_volume_syntax(&definition) {
        return false;
    }
    let printable_height = session.float("printable_height");
    if !crate::bed_exclusion::is_valid_bed_exclude_volumes_string(&definition, printable_height) {
        session.messages.push(DialogMessage {
            text: "Invalid collision volume format. Use XxY, XxY, ... or ZMIN..ZMAX;XxY, XxY, ... and separate multiple volumes with |.".to_owned(),
            title: String::new(),
            buttons: DialogButtons::Ok,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
            answer: DialogAnswer::Ok,
            checkbox: false,
            changes: Vec::new(),
            choices: Vec::new(),
        });
        return true;
    }
    let mut converted = session.config.clone();
    crate::bed_exclusion::append_bed_exclude_volumes(&mut converted, &definition);
    let pairs = if session.enum_is("bed_exclude_volume_mode", "per_extruder") {
        let per = match converted.option("extruder_bed_exclude_volumes") {
            ConfigValue::Strings(values) => values,
            _ => Vec::new(),
        };
        vec![(
            "extruder_bed_exclude_volumes",
            crate::options::encode_config_value_by_key(
                "extruder_bed_exclude_volumes",
                &serde_json::to_string(&per).expect("strings JSON"),
            )
            .expect("extruder_bed_exclude_volumes token"),
            ConfigValue::Strings(per),
        )]
    } else {
        let current = match session.config.option("bed_exclude_volumes") {
            ConfigValue::Text(value) => value,
            _ => String::new(),
        };
        let next = if current.is_empty() {
            definition.clone()
        } else {
            format!("{current}|{definition}")
        };
        vec![PairFactory::string("bed_exclude_volumes", &next)]
    };
    session.dialog_guard = true;
    session.ask(
        DialogSpec {
            text: "This definition contains collision-volume syntax. Add it to the toolhead collision volumes for G-code checking and travel avoidance? The existing excluded bed area will be preserved.".to_owned(),
            title: "Add collision volumes",
            buttons: DialogButtons::YesNo,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
            apply_guard: true,
        },
        vec![
            (DialogAnswer::Yes, pairs),
            (DialogAnswer::No, Vec::new()),
            (DialogAnswer::Ok, Vec::new()),
            (DialogAnswer::Cancel, Vec::new()),
        ],
        None,
    );
    session.dialog_guard = false;
    true
}

fn bed_exclude_volume_mode_change(session: &mut Session<'_>) {
    let current = strings(session, "extruder_bed_exclude_volumes");
    let shared = match session.config.option("bed_exclude_volumes") {
        ConfigValue::Text(value) => value,
        _ => String::new(),
    };
    let count = extruder_count(session);
    if current.iter().all(String::is_empty) && count > 0 {
        let valid = crate::bed_exclusion::is_valid_bed_exclude_volumes_string(&shared, f64::MAX);
        let next = vec![if valid { shared } else { String::new() }; count];
        apply_strings(session, "extruder_bed_exclude_volumes", &next);
    }
}

fn parallel_printheads_change(session: &mut Session<'_>) {
    if !session.boolean("support_parallel_printheads") {
        return;
    }
    let count = session.int("parallel_printheads_count");
    let areas = strings(session, "parallel_printheads_bed_exclude_areas");
    let area = if count > 0 {
        areas.get((count - 1) as usize).cloned().unwrap_or_default()
    } else {
        String::new()
    };
    apply_raw(session, "bed_exclude_area", &area);
}

fn layer_height_change(session: &mut Session<'_>, base: &str, index: usize) {
    let key = if base.contains("min_layer_height") {
        "min_layer_height"
    } else if base.contains("max_layer_height") {
        "max_layer_height"
    } else {
        return;
    };
    let mut values = match session.config.option(key) {
        ConfigValue::Floats(values) => values,
        _ => Vec::new(),
    };
    if index < values.len() {
        let value = values[index];
        values.fill(value);
        apply_floats(session, key, &values);
    }
}

fn pellet_change(session: &mut Session<'_>, base: &str) {
    if base == "pellet_flow_coefficient" {
        let coefficient = super::float_at(session, "pellet_flow_coefficient", 0);
        let diameter = (4.0 / (std::f64::consts::PI * coefficient)).sqrt();
        apply_floats(session, "filament_diameter", &[diameter]);
    } else if base == "filament_diameter" {
        let diameter = super::float_at(session, "filament_diameter", 0);
        let coefficient = 4.0 / (diameter * diameter * std::f64::consts::PI);
        apply_floats(session, "pellet_flow_coefficient", &[coefficient]);
    }
}

fn bool_value_at(session: &Session<'_>, key: &str, index: usize) -> bool {
    match session.config.option(key) {
        ConfigValue::Bool(value) => value,
        ConfigValue::Bools(values) => values
            .get(index)
            .or_else(|| values.first())
            .copied()
            .unwrap_or(false),
        _ => false,
    }
}
