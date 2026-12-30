use crate::config_rules::value_change::session::{
    DialogAnswer, DialogButtons, DialogSpec, Session,
};
use crate::config_rules::value_change::tab;
use crate::config_rules::{ConfigChangeOutcome, ConfigRuleFacts, ValueChangeState};

use super::toggle::update_input_shaper_for_flavor;
use super::{PrinterRuleInput, extruder_page_data_index, value};

fn retract_wipe_clamp(
    config: &mut crate::DynamicPrintConfig,
    opt_key: &str,
    data_idx: Option<usize>,
) {
    let Some(pos) = opt_key.find('#').filter(|&pos| pos > 0) else {
        return;
    };
    let pure = &opt_key[..pos];
    if pure != "retract_after_wipe" && pure != "retract_before_wipe" {
        return;
    }
    let index = data_idx.unwrap_or_else(|| opt_key[pos + 1..].parse::<usize>().unwrap_or(0));
    let incoming = value::float_at(config, pure, index);
    let before_raw = if pure == "retract_before_wipe" {
        incoming
    } else {
        value::float_at(config, "retract_before_wipe", index)
    };
    let after_raw = if pure == "retract_after_wipe" {
        incoming
    } else {
        value::float_at(config, "retract_after_wipe", index)
    };
    let before = before_raw.clamp(0.0, 100.0);
    let after = after_raw.clamp(0.0, 100.0);
    if pure == "retract_before_wipe" && before != before_raw {
        value::set_float_at(config, "retract_before_wipe", index, before);
    }
    if pure == "retract_after_wipe" && after != after_raw {
        value::set_float_at(config, "retract_after_wipe", index, after);
    }
    if after > 100.0 - before {
        value::set_float_at(config, "retract_after_wipe", index, 100.0 - before);
    }
}

fn pellet_diameter(config: &mut crate::DynamicPrintConfig, opt_key: &str) {
    if opt_key == "pellet_flow_coefficient" {
        let coefficient = value::float_at(config, "pellet_flow_coefficient", 0);
        let diameter = (4.0 / (std::f64::consts::PI * coefficient)).sqrt();
        value::set_floats(config, "filament_diameter", &[diameter]);
    } else if opt_key == "filament_diameter" {
        let diameter = value::float_at(config, "filament_diameter", 0);
        let coefficient = 4.0 / (diameter.powi(2) * std::f64::consts::PI);
        value::set_floats(config, "pellet_flow_coefficient", &[coefficient]);
    }
}

fn bed_exclude_mode_copy(config: &mut crate::DynamicPrintConfig, fact_mode: &str) {
    if fact_mode != "per_extruder" {
        return;
    }
    let per = value::string_vector(config, "extruder_bed_exclude_volumes");
    if per.iter().any(|entry| !entry.is_empty()) {
        return;
    }
    let shared = value::text_at(config, "bed_exclude_volumes", 0);
    let count = value::extruder_count(config);
    if count == 0 {
        return;
    }
    let value =
        if crate::options::bed_exclusion::is_valid_bed_exclude_volumes_string(&shared, f64::MAX) {
            shared
        } else {
            String::new()
        };
    value::set_strings(config, "extruder_bed_exclude_volumes", &vec![value; count]);
}

fn long_retractions_warning(session: &mut Session<'_>, config_is_active: bool) {
    if !config_is_active {
        return;
    }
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

fn propagate_layer_height(
    config: &mut crate::DynamicPrintConfig,
    opt_key: &str,
    count: usize,
    bbl: bool,
) {
    if !bbl || count <= 1 {
        return;
    }
    let Some(pos) = opt_key.find('#') else {
        return;
    };
    let pure = &opt_key[..pos];
    if pure != "min_layer_height" && pure != "max_layer_height" {
        return;
    }
    let index = opt_key[pos + 1..].parse::<usize>().unwrap_or(0);
    let mut values = value::float_vector(config, pure);
    if index >= values.len() {
        return;
    }
    let selected = values[index];
    values.fill(selected);
    value::set_floats(config, pure, &values);
}

/// `TabPrinter::on_value_change` (`7128-7184`) then the printer branches of
/// `Tab::on_value_change` (`2113-2665`), sharing the process value-change session.
pub fn printer_change(
    config: &mut crate::DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    state: &mut ValueChangeState,
    input: PrinterRuleInput,
    opt_key: &str,
    answers: &[DialogAnswer],
    checkboxes: &[bool],
) -> ConfigChangeOutcome {
    let initial = config.clone();
    let pos = opt_key.find('#').filter(|&pos| pos > 0);
    let data_idx = pos.and_then(|_| extruder_page_data_index(opt_key, facts, input));
    let opt_idx = data_idx.unwrap_or_else(|| {
        pos.map(|pos| opt_key[pos + 1..].parse::<usize>().unwrap_or(0))
            .unwrap_or(0)
    });
    let tab_key = if let (Some(pos), Some(_)) = (pos, data_idx) {
        format!("{}#{}", &opt_key[..pos], input.active_extruder.max(0))
    } else {
        opt_key.to_owned()
    };
    retract_wipe_clamp(config, opt_key, data_idx);
    let mut session = Session::new(config, facts, state, answers, checkboxes);
    session.printer_input = Some(input);
    let pure = opt_key.split('#').next().unwrap_or(opt_key);
    match pure {
        "gcode_flavor" => {
            let before = session
                .config
                .token("input_shaping_type")
                .unwrap_or("")
                .to_owned();
            let flavor = value::enum_at(session.config, "gcode_flavor");
            update_input_shaper_for_flavor(session.config, &flavor);
            if session.config.token("input_shaping_type").unwrap_or("") != before {
                session.run_printer_update(input);
            }
        }
        "bed_exclude_volume_mode" => {
            let before = session
                .config
                .token("extruder_bed_exclude_volumes")
                .unwrap_or("")
                .to_owned();
            let mode = value::enum_at(session.config, "bed_exclude_volume_mode");
            bed_exclude_mode_copy(session.config, &mode);
            if session
                .config
                .token("extruder_bed_exclude_volumes")
                .unwrap_or("")
                != before
            {
                session.run_printer_update(input);
            }
        }
        "pellet_flow_coefficient" | "filament_diameter" => pellet_diameter(session.config, pure),
        _ => {}
    }
    tab::run(&mut session, &tab_key);
    if pure == "long_retractions_when_cut"
        && value::bool_at(session.config, "long_retractions_when_cut", opt_idx)
    {
        long_retractions_warning(&mut session, true);
    }
    if pure == "single_extruder_multi_material" {
        if value::bool_at(session.config, pure, 0) && value::extruder_count(session.config) > 1 {
            super::extruder_count::set_num_extruders(session.config, 1);
            session.run_printer_update(input);
        } else if !value::bool_at(session.config, pure, 0)
            && value::set_token(session.config, "purge_in_prime_tower", "0")
        {
            session.run_printer_update(input);
        }
    }
    if pure == "min_layer_height" || pure == "max_layer_height" {
        let before = session.config.token(pure).unwrap_or("").to_owned();
        let count = value::extruder_count(session.config);
        propagate_layer_height(session.config, &tab_key, count, facts.is_bbl_printer);
        if session.config.token(pure).unwrap_or("") != before {
            session.run_printer_update(input);
        }
    }
    session.run_printer_update(input);
    let calls = session.printer_calls.clone();
    let changes = value::final_changes(&initial, session.config);
    let mut outcome = session.finish();
    outcome.changes = changes.clone();
    ConfigChangeOutcome {
        messages: outcome.messages,
        changes,
        app_config_writes: outcome.app_config_writes,
        result: outcome.result,
        fields: crate::config_rules::ConfigRuleOutcome {
            calls,
            changes: outcome.changes,
        },
    }
}
