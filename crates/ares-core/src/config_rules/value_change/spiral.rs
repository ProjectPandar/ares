use crate::PrinterStructure;
use crate::config_rules::value_change::session::{
    DialogAnswer, DialogButtons, DialogSpec, Pair, PairFactory, Session,
};

fn dialog_text(session: &Session<'_>, is_object_config: bool) -> String {
    let mut text = String::from(
        "Spiral mode only works when wall loops is 1, support is disabled, clumping detection by probing is disabled, top shell layers is 0, sparse infill density is 0 and timelapse type is traditional.",
    );
    if session.facts.printer.printer_structure == PrinterStructure::I3 {
        text.push_str(" But machines with I3 structure will not generate timelapse videos.");
    }
    if !is_object_config {
        text.push_str("\n\nChange these settings automatically?\nYes - Change these settings and enable spiral/vase mode automatically\nNo  - Cancel enabling spiral mode");
    }
    text
}

fn yes_pairs() -> Vec<Pair> {
    vec![
        PairFactory::int("wall_loops", 1),
        PairFactory::int("top_shell_layers", 0),
        PairFactory::percent("sparse_infill_density", 0.0),
        PairFactory::bool("enable_support", false),
        PairFactory::int("enforce_support_layers", 0),
        PairFactory::bool("detect_thin_wall", false),
        PairFactory::bool("overhang_reverse", false),
        PairFactory::enum_token("timelapse_type", "0"),
        PairFactory::bool("enable_wrapping_detection", false),
    ]
}

fn no_pairs() -> Vec<Pair> {
    vec![PairFactory::bool("spiral_mode", false)]
}

pub(super) fn show_dialog(session: &mut Session<'_>, is_object_config: bool) -> DialogAnswer {
    let text = dialog_text(session, is_object_config);
    let buttons = if is_object_config {
        DialogButtons::Ok
    } else {
        DialogButtons::YesNo
    };
    let forced = is_object_config.then_some(DialogAnswer::Yes);
    let response = session.ask(
        DialogSpec {
            text,
            title: "",
            buttons,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
            apply_guard: false,
        },
        Vec::new(),
        forced,
    );
    response.answer
}

/// Spiral prompt recorded by `update_print_fff_config`; answer YES applies the
/// nine spiral settings, any other answer disables spiral mode.
pub(super) fn ask_update_dialog(session: &mut Session<'_>, is_object_config: bool) -> DialogAnswer {
    let text = dialog_text(session, is_object_config);
    let buttons = if is_object_config {
        DialogButtons::Ok
    } else {
        DialogButtons::YesNo
    };
    let (effects, forced) = if is_object_config {
        (
            vec![(DialogAnswer::Ok, yes_pairs())],
            Some(DialogAnswer::Ok),
        )
    } else {
        (
            vec![
                (DialogAnswer::Yes, yes_pairs()),
                (DialogAnswer::No, no_pairs()),
                (DialogAnswer::Ok, no_pairs()),
                (DialogAnswer::Cancel, no_pairs()),
            ],
            None,
        )
    };
    let response = session.ask(
        DialogSpec {
            text,
            title: "",
            buttons,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
            apply_guard: false,
        },
        effects,
        forced,
    );
    response.answer
}
