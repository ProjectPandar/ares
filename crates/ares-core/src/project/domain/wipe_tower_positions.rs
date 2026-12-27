use super::Project;
use crate::project::raw_settings::RawConfigValue;

/// Pads `wipe_tower_x` and `wipe_tower_y` to one entry per plate by repeating
/// the first entry in both the applied print settings and the raw project
/// settings (`PartPlate.cpp:6331-6338`, `set_at` on a short list).
pub fn pad_wipe_tower_positions(project: &mut Project, plate_count: usize) {
    if plate_count == 0 {
        return;
    }
    let raw = &mut project.documents.project_settings_raw;
    let print = &project.settings.project.print;
    for (key, positions, default) in [
        ("wipe_tower_x", &print.wipe_tower_x.0, 15.0),
        ("wipe_tower_y", &print.wipe_tower_y.0, 220.0),
    ] {
        let first = positions
            .first()
            .map_or_else(|| default.to_string(), |position| position.0.to_string());
        match raw.get_mut(key) {
            Some(RawConfigValue::List(entries)) => {
                if entries.is_empty() {
                    entries.resize(plate_count, RawConfigValue::Text(first));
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
