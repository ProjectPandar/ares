use crate::config_rules::value_change::session::{
    DialogAnswer, DialogButtons, DialogSpec, Pair, PairFactory, Session,
};
use crate::config_rules::value_change::spiral;

const EPSILON: f64 = 1e-4;
const IRONING_SPACING_MIN: f64 = 0.05;

fn ok_dialog(session: &mut Session<'_>, text: impl Into<String>, pairs: Vec<Pair>) {
    session.ask(
        DialogSpec {
            text: text.into(),
            title: "",
            buttons: DialogButtons::Ok,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
        },
        vec![(DialogAnswer::Ok, pairs)],
        Some(DialogAnswer::Ok),
    );
}

pub(super) fn run(
    session: &mut Session<'_>,
    is_global: bool,
    is_plate: bool,
    is_object: bool,
) -> f64 {
    let is_belt = session.facts.printer.belt_printer;
    let has_raft = session.int("raft_layers") > 0;
    let has_shield = !session.enum_is("draft_shield", "disabled");
    if is_belt && (has_raft || has_shield) {
        let mut pairs = Vec::new();
        if has_raft {
            pairs.push(PairFactory::int("raft_layers", 0));
        }
        if has_shield {
            pairs.push(PairFactory::enum_token("draft_shield", "disabled"));
        }
        ok_dialog(
            session,
            "Raft and draft shield are not available on belt printers.\nThey have been disabled.",
            pairs,
        );
    }

    let layer_height = session.float("layer_height");
    if layer_height < EPSILON {
        ok_dialog(
            session,
            "Layer height too small\nIt has been reset to 0.2",
            vec![PairFactory::float("layer_height", 0.2)],
        );
    }
    if session.float("ironing_spacing") < IRONING_SPACING_MIN {
        ok_dialog(
            session,
            "Ironing spacing too small\nIt has been reset to 0.1",
            vec![PairFactory::float("ironing_spacing", 0.1)],
        );
    }
    if session.float("support_ironing_spacing") < IRONING_SPACING_MIN {
        ok_dialog(
            session,
            "Ironing spacing too small\nIt has been reset to 0.1",
            vec![PairFactory::float("support_ironing_spacing", 0.1)],
        );
    }
    if session.float("initial_layer_print_height") < EPSILON {
        ok_dialog(
            session,
            "Zero initial layer height is invalid.\n\nThe first layer height will be reset to 0.2.",
            vec![PairFactory::float("initial_layer_print_height", 0.2)],
        );
    }
    if session.float("xy_hole_compensation").abs() > 2.0 {
        ok_dialog(
            session,
            "This setting is only used for tuning model size by small amounts.\nFor example, when the model size has small errors or when tolerances are incorrect. For large adjustments, please use the model scale function.\n\nThe value will be reset to 0.",
            vec![PairFactory::float("xy_hole_compensation", 0.0)],
        );
    }
    if session.float("xy_contour_compensation").abs() > 2.0 {
        ok_dialog(
            session,
            "This setting is only used for tuning model size by small amounts.\nFor example, when the model size has small errors or when tolerances are incorrect. For large adjustments, please use the model scale function.\n\nThe value will be reset to 0.",
            vec![PairFactory::float("xy_contour_compensation", 0.0)],
        );
    }
    if session.float("elefant_foot_compensation") > 1.0 {
        ok_dialog(
            session,
            "The elephant foot compensation value is too large.\nIf there are significant elephant foot issues, please check other settings.\nThe bed temperature may be too high, for example.\n\nThe value will be reset to 0.",
            vec![PairFactory::float("elefant_foot_compensation", 0.0)],
        );
    }

    if session.boolean("enable_wrapping_detection")
        && !session.facts.printer.support_wrapping_detection
    {
        session.apply_pairs(vec![PairFactory::bool("enable_wrapping_detection", false)]);
    }

    let sparse_infill_density = session.float("sparse_infill_density");
    let spiral_is_compatible = session.int("wall_loops") == 1
        && session.int("top_shell_layers") == 0
        && sparse_infill_density == 0.0
        && !session.boolean("enable_support")
        && session.int("enforce_support_layers") == 0
        && !session.boolean("detect_thin_wall")
        && !session.boolean("overhang_reverse")
        && session.enum_is("timelapse_type", "0")
        && !session.boolean("enable_wrapping_detection");
    if !is_plate && session.boolean("spiral_mode") && !spiral_is_compatible {
        spiral::ask_update_dialog(session, is_object);
    }
    let _ = is_global;
    layer_height
}
