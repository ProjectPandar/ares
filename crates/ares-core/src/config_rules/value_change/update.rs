use crate::config_rules::value_change::session::Session;

mod early;
mod late;

pub(super) fn run(session: &mut Session<'_>) {
    let is_global = session.facts.is_global_config();
    let is_plate = session.facts.is_plate_config();
    let is_object = !is_global && !is_plate;
    let layer_height = early::run(session, is_global, is_plate, is_object);
    late::run(session, is_global, layer_height);
}
