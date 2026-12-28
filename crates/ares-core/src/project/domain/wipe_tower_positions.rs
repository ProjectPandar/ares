use super::Project;
use crate::OrcaFloat;
use crate::project::raw_settings::RawConfigValue;

/// Pads `wipe_tower_x` and `wipe_tower_y` to one entry per plate by repeating
/// the first entry in both the applied print settings and the raw project
/// settings (`PartPlate.cpp:6331-6338`, `set_at` on a short list).
pub fn pad_wipe_tower_positions(project: &mut Project, plate_count: usize) {
    if plate_count == 0 {
        return;
    }
    let print = &mut project.settings.project.print;
    for (positions, default) in [
        (&mut print.wipe_tower_x.0, 15.0),
        (&mut print.wipe_tower_y.0, 220.0),
    ] {
        if positions.is_empty() {
            positions.push(OrcaFloat(default));
        }
        if positions.len() < plate_count {
            positions.resize(plate_count, positions[0]);
        }
    }
    let first_x = project.settings.project.print.wipe_tower_x.0[0];
    let first_y = project.settings.project.print.wipe_tower_y.0[0];
    let raw = &mut project.documents.project_settings_raw;
    for (key, positions, first) in [
        (
            "wipe_tower_x",
            &project.settings.project.print.wipe_tower_x.0,
            first_x,
        ),
        (
            "wipe_tower_y",
            &project.settings.project.print.wipe_tower_y.0,
            first_y,
        ),
    ] {
        match raw.get_mut(key) {
            Some(RawConfigValue::List(entries)) => {
                if entries.is_empty() {
                    entries.resize(plate_count, RawConfigValue::Text(first.0.to_string()));
                } else if entries.len() < plate_count {
                    entries.resize(plate_count, entries[0].clone());
                }
            }
            _ => {
                let entries = positions
                    .iter()
                    .map(|position| RawConfigValue::Text(position.0.to_string()))
                    .collect();
                raw.insert(key.to_owned(), RawConfigValue::List(entries));
            }
        }
    }
}
