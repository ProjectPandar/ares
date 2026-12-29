mod infill;
mod timelapse;
mod tower;

use crate::OptionMode;
use crate::config_rules::value_change::layer_height;
use crate::config_rules::value_change::session::{
    DialogAnswer, DialogButtons, DialogSpec, Pair, PairFactory, Session,
};

fn has_filaments(session: &Session<'_>, targets: &[&str]) -> bool {
    session
        .facts
        .model_materials
        .iter()
        .any(|material| targets.iter().any(|target| material == target))
}

fn filament<'a>(
    session: &Session<'a>,
    id: i64,
) -> Option<&'a crate::config_rules::FilamentRuleFacts> {
    if id < 0 {
        return None;
    }
    session.facts.filaments.get(id as usize)
}

fn is_soluble(session: &Session<'_>, id: i64) -> bool {
    filament(session, id).is_some_and(|filament| filament.filament_soluble)
}

fn is_support(session: &Session<'_>, id: i64, strict_check: bool) -> bool {
    let Some(filament) = filament(session, id) else {
        return false;
    };
    if !strict_check && (filament.filament_type == "PETG" || filament.filament_type == "PLA") {
        let model_filaments: &[&str] = if filament.filament_type == "PETG" {
            &["PLA"]
        } else {
            &["PETG", "TPU", "TPU-AMS"]
        };
        if has_filaments(session, model_filaments) {
            return true;
        }
    }
    filament.filament_is_support
}

pub(super) fn run(session: &mut Session<'_>, opt_key: &str) {
    match opt_key {
        "enable_prime_tower" => tower::enable_prime_tower(session),
        "enable_wrapping_detection" => tower::enable_wrapping_detection(session),
        "precise_z_height" => tower::precise_z_height(session),
        "timelapse_type" => timelapse::timelapse_type(session),
        "wipe_tower_no_sparse_layers" => timelapse::wipe_tower_no_sparse_layers(session),
        "print_sequence" => timelapse::print_sequence(session),
        "sparse_infill_rotate_template" => infill::sparse_infill_rotate_template(session),
        "layer_height" => {
            // Tab.cpp only uses the bool to refresh the plater; the check's message is in the session.
            let _ = layer_height::check_layer_height(session);
        }
        _ => {}
    }
    if opt_key == "support_type" && session.facts.mode == OptionMode::Simple {
        session.apply_pairs(vec![PairFactory::enum_token("support_style", "default")]);
    }

    if opt_key == "support_filament" {
        let filament_id = session.int("support_filament") - 1;
        if is_support(session, filament_id, false)
            && !is_soluble(session, filament_id)
            && !has_filaments(session, &["TPU", "TPU-AMS"])
        {
            session.ask(
                DialogSpec {
                    text: "Non-soluble support materials are not recommended for support base.\nAre you sure to use them for support base?\n".to_owned(),
                    title: "",
                    buttons: DialogButtons::YesNo,
                    ok_label: None,
                    yes_label: None,
                    no_label: None,
                    dsa: false,
            apply_guard: false,
        },
                vec![
                    (DialogAnswer::Yes, Vec::new()),
                    (DialogAnswer::No, vec![PairFactory::int("support_filament", 0)]),
                    (DialogAnswer::Ok, Vec::new()),
                    (DialogAnswer::Cancel, Vec::new()),
                ],
                None,
            );
        }
    }

    if opt_key == "support_interface_filament" {
        let filament_id = session.int("support_filament") - 1;
        let interface_filament_id = session.int("support_interface_filament") - 1;
        let support_material = is_support(session, interface_filament_id, false);
        let recommended = session.float("support_top_z_distance") == 0.0
            && session.float("support_interface_spacing") == 0.0
            && session.enum_is("support_interface_pattern", "rectilinear_interlaced");
        if (support_material && !recommended)
            || (is_soluble(session, interface_filament_id) && !is_soluble(session, filament_id))
        {
            let interface_soluble = is_soluble(session, interface_filament_id);
            let text = if !interface_soluble {
                "When using support material for the support interface, we recommend the following settings:\n0 top Z distance, 0 interface spacing, interlaced rectilinear pattern and disable independent support layer height.\n\nChange these settings automatically?\nYes - Change these settings automatically.\nNo  - Do not change these settings for me."
            } else {
                "When using soluble material for the support interface, we recommend the following settings:\n0 top Z distance, 0 interface spacing, interlaced rectilinear pattern, disable independent support layer height and use soluble materials for both support interface and support base.\n\nChange these settings automatically?\nYes - Change these settings automatically.\nNo  - Do not change these settings for me."
            };
            let mut yes_pairs: Vec<Pair> = vec![
                PairFactory::float("support_top_z_distance", 0.0),
                PairFactory::float("support_interface_spacing", 0.0),
                PairFactory::enum_token("support_interface_pattern", "rectilinear_interlaced"),
                PairFactory::bool("independent_support_layer_height", false),
            ];
            let interface_type = filament(session, interface_filament_id)
                .map(|filament| filament.filament_type.as_str())
                .unwrap_or("");
            if (interface_type == "PLA" && has_filaments(session, &["TPU", "TPU-AMS"]))
                || (interface_soluble && !is_soluble(session, filament_id))
            {
                yes_pairs.push(PairFactory::int(
                    "support_filament",
                    interface_filament_id + 1,
                ));
            }
            session.ask(
                DialogSpec {
                    text: text.to_owned(),
                    title: "Suggestion",
                    buttons: DialogButtons::YesNo,
                    ok_label: None,
                    yes_label: None,
                    no_label: None,
                    dsa: false,
                    apply_guard: false,
                },
                vec![
                    (DialogAnswer::Yes, yes_pairs),
                    (DialogAnswer::No, Vec::new()),
                    (DialogAnswer::Ok, Vec::new()),
                    (DialogAnswer::Cancel, Vec::new()),
                ],
                None,
            );
        }
    }

    if opt_key == "make_overhang_printable" && session.boolean("make_overhang_printable") {
        session.ask(
            DialogSpec {
                text: "Enabling this option will modify the model's shape. If your print requires precise dimensions or is part of an assembly, it's important to double-check whether this change in geometry impacts the functionality of your print.\n\nAre you sure you want to enable this option?".to_owned(),
                title: "",
                buttons: DialogButtons::YesNo,
                ok_label: None,
                yes_label: Some("Enable"),
                no_label: Some("Cancel"),
                dsa: false,
            apply_guard: false,
        },
            vec![
                (DialogAnswer::Yes, Vec::new()),
                (
                    DialogAnswer::No,
                    vec![PairFactory::bool("make_overhang_printable", false)],
                ),
                (DialogAnswer::Ok, Vec::new()),
                (DialogAnswer::Cancel, Vec::new()),
            ],
            None,
        );
    }
}
