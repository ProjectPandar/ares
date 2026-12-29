use crate::config_rules::value_change::session::{
    DialogAnswer, DialogButtons, DialogSpec, PairFactory, Session,
};

fn safe_pattern(session: &Session<'_>) -> bool {
    ["rectilinear", "line", "zigzag", "crosszag", "lockedzag"]
        .into_iter()
        .any(|pattern| session.enum_is("sparse_infill_pattern", pattern))
}

pub(super) fn sparse_infill_rotate_template(session: &mut Session<'_>) {
    let new_value = session.token("sparse_infill_rotate_template").to_owned();
    let is_safe = safe_pattern(session) || new_value.is_empty();
    let had_previous = !session
        .state
        .last_sparse_infill_rotate_template_value
        .is_empty();
    if !is_safe && !had_previous {
        session.ask(
            DialogSpec {
                text: "Infill patterns are typically designed to handle rotation automatically to ensure proper printing and achieve their intended effects (e.g., Gyroid, Cubic). Rotating the current sparse infill pattern may lead to insufficient support. Please proceed with caution and thoroughly check for any potential printing issues. Are you sure you want to enable this option?\n\nAre you sure you want to enable this option?".to_owned(),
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
                    vec![PairFactory::string("sparse_infill_rotate_template", "")],
                ),
                (DialogAnswer::Ok, Vec::new()),
                (DialogAnswer::Cancel, Vec::new()),
            ],
            None,
        );
    }
    session.state.last_sparse_infill_rotate_template_value =
        session.token("sparse_infill_rotate_template").to_owned();
}
