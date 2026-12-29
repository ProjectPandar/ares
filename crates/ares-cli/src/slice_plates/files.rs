use std::{fs, path::Path};

pub(super) fn has_plate_dir(directory: Option<&Path>) -> bool {
    let Some(dir) = directory else {
        return false;
    };
    fs::read_dir(dir).ok().is_some_and(|entries| {
        entries.flatten().any(|entry| {
            entry.path().is_dir()
                && entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| name.starts_with("plate_") && name.ends_with(".gcode"))
        })
    })
}
