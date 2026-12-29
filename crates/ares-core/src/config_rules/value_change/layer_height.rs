use crate::config_rules::value_change::session::{
    DialogAnswer, DialogButtons, DialogSpec, PairFactory, Session,
};

const EPSILON: f64 = 1e-4;

pub(super) fn check_layer_height(session: &mut Session<'_>) -> bool {
    let min = session
        .facts
        .printer
        .min_layer_height
        .iter()
        .copied()
        .reduce(f64::min)
        .unwrap_or(0.0);
    let max = session
        .facts
        .printer
        .max_layer_height
        .iter()
        .copied()
        .reduce(f64::max)
        .unwrap_or(0.0);
    let layer_height = session.float("layer_height");

    if min > EPSILON && layer_height < EPSILON {
        let text = format!(
            "Layer height is too small. It will be set to the minimum ({} mm).",
            crate::options::format_number(min)
        );
        session.ask(
            DialogSpec {
                text,
                title: "",
                buttons: DialogButtons::Ok,
                ok_label: Some("OK"),
                yes_label: None,
                no_label: None,
                dsa: false,
                apply_guard: false,
            },
            vec![
                (
                    DialogAnswer::Ok,
                    vec![PairFactory::float("layer_height", min)],
                ),
                (
                    DialogAnswer::Cancel,
                    vec![PairFactory::float("layer_height", min)],
                ),
            ],
            Some(DialogAnswer::Ok),
        );
        return true;
    }
    if max > EPSILON && layer_height > max + EPSILON {
        return out_of_range_dialog(session, max);
    }
    if min > EPSILON && layer_height < min - EPSILON {
        return out_of_range_dialog(session, min);
    }
    false
}

fn out_of_range_dialog(session: &mut Session<'_>, clamp_to: f64) -> bool {
    let text = format!(
        "Layer height is outside the limits set in Printer Settings -> Extruder -> Layer height limits, this may cause printing quality issues.\n\nAdjust it to the limit ({} mm) automatically?",
        crate::options::format_number(clamp_to)
    );
    let response = session.ask(
        DialogSpec {
            text,
            title: "",
            buttons: DialogButtons::YesNo,
            ok_label: None,
            yes_label: Some("Adjust"),
            no_label: Some("Ignore"),
            dsa: false,
            apply_guard: true,
        },
        vec![
            (
                DialogAnswer::Yes,
                vec![PairFactory::float("layer_height", clamp_to)],
            ),
            (DialogAnswer::No, Vec::new()),
            (DialogAnswer::Cancel, Vec::new()),
        ],
        None,
    );
    response.answer == DialogAnswer::Yes
}
