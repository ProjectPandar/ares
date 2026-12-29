use crate::config_rules::value_change::session::{
    DialogAnswer, DialogButtons, DialogSpec, PairFactory, Session,
};

fn ok_notice(session: &mut Session<'_>, text: &str, key: &'static str, token: &'static str) {
    session.ask(
        DialogSpec {
            text: text.to_owned(),
            title: "Warning",
            buttons: DialogButtons::Ok,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
            apply_guard: false,
        },
        vec![(DialogAnswer::Ok, vec![PairFactory::enum_token(key, token)])],
        Some(DialogAnswer::Ok),
    );
}

pub(super) fn timelapse_type(session: &mut Session<'_>) {
    let smooth = session.enum_is("timelapse_type", "1");
    if smooth && session.boolean("wipe_tower_no_sparse_layers") {
        session.ask(
            DialogSpec {
                text: "Smooth timelapse needs a prime tower on every layer, which is not compatible with \"No sparse layers\". \"No sparse layers\" has been turned off.".to_owned(),
                title: "Warning",
                buttons: DialogButtons::Ok,
                ok_label: None,
                yes_label: None,
                no_label: None,
                dsa: false,
            apply_guard: false,
        },
            vec![(
                DialogAnswer::Ok,
                vec![PairFactory::bool("wipe_tower_no_sparse_layers", false)],
            )],
            Some(DialogAnswer::Ok),
        );
    }
    let wipe_tower_enabled = session.boolean("enable_prime_tower");
    if !wipe_tower_enabled && smooth {
        session.ask(
            DialogSpec {
                text: "A prime tower is required for smooth timelapse mode. There may be flaws on the model without prime tower. Do you want to enable the prime tower?".to_owned(),
                title: "Warning",
                buttons: DialogButtons::YesNo,
                ok_label: None,
                yes_label: None,
                no_label: None,
                dsa: false,
            apply_guard: false,
        },
            vec![
                (
                    DialogAnswer::Yes,
                    vec![PairFactory::bool("enable_prime_tower", true)],
                ),
                (DialogAnswer::No, Vec::new()),
                (DialogAnswer::Ok, Vec::new()),
                (DialogAnswer::Cancel, Vec::new()),
            ],
            None,
        );
    }
}

pub(super) fn wipe_tower_no_sparse_layers(session: &mut Session<'_>) {
    if !session.boolean("wipe_tower_no_sparse_layers") {
        return;
    }
    if session.enum_is("timelapse_type", "1") {
        ok_notice(
            session,
            "\"No sparse layers\" is not compatible with smooth timelapse, which needs a prime tower on every layer. Timelapse has been switched to traditional mode.",
            "timelapse_type",
            "0",
        );
    }
}

pub(super) fn print_sequence(session: &mut Session<'_>) {
    if !session.enum_is("print_sequence", "by object") {
        return;
    }
    if session.facts.printer.printer_structure != crate::PrinterStructure::I3 {
        return;
    }
    session.ask(
        DialogSpec {
            text: "The current printer does not support timelapse in Traditional Mode when printing By-Object.\n\nStill print by object?".to_owned(),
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
            (
                DialogAnswer::No,
                vec![PairFactory::enum_token("print_sequence", "by layer")],
            ),
            (DialogAnswer::Ok, Vec::new()),
            (DialogAnswer::Cancel, Vec::new()),
        ],
        None,
    );
}
