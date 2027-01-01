//! `PartPlate::check_mixture_filament_compatible` (`PartPlate.cpp:3847-3888`).

use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

pub(super) fn check(config: &DynamicPrintConfig, used: &[i32]) -> Option<String> {
    let types = config.option("filament_type");
    let types = types.strings();
    let mut selected: Vec<&str> = Vec::new();
    for &filament in used {
        if types.is_empty() {
            continue;
        }
        let index = usize::try_from(filament - 1).unwrap_or(usize::MAX);
        let kind = types.get(index).unwrap_or(&types[0]).as_str();
        if !selected.contains(&kind) {
            selected.push(kind);
        }
    }
    for (i, first) in selected.iter().enumerate() {
        for second in &selected[i + 1..] {
            if incompatible(first, second) {
                return Some(format!(
                    "Mixing {first} with {second} in printing is not recommended.\n"
                ));
            }
        }
    }
    None
}

fn incompatible(first: &str, second: &str) -> bool {
    (first == "PVA" && second == "PETG") || (first == "PETG" && second == "PVA")
}
