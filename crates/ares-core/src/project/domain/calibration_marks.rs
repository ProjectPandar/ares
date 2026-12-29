//! Preset dirty-key bookkeeping for calibration edits.

use super::{Point3d, Project, Transform3d};
use crate::SliceError;
use crate::project::raw_settings::RawConfigValue;

/// Marks keys as authored in the project `different_settings_to_system`
/// list (the preset dirty-tracking key used by project refresh/export).
pub(super) fn mark_preset_dirty(
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
    slot: usize,
    keys: &[&str],
) -> Result<(), SliceError> {
    let mut list = match raw.get("different_settings_to_system") {
        Some(RawConfigValue::List(items)) => items.clone(),
        _ => Vec::new(),
    };
    let filaments = raw
        .get("filament_settings_id")
        .map_or(1, RawConfigValue::len);
    let slots = (filaments + 2).max(slot + 1);
    while list.len() < slots {
        list.push(RawConfigValue::Text(String::new()));
    }
    let mut parts: Vec<String> = list[slot]
        .token()
        .unwrap_or_default()
        .split(';')
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    for key in keys {
        if !parts.iter().any(|part| part == key) {
            parts.push((*key).to_owned());
        }
    }
    parts.sort();
    list[slot] = RawConfigValue::Text(parts.join(";"));
    raw.insert(
        "different_settings_to_system".to_owned(),
        RawConfigValue::List(list),
    );
    Ok(())
}

pub(super) fn mark_filament_dirty(
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
    filament_slot: usize,
    keys: &[&str],
) -> Result<(), SliceError> {
    mark_preset_dirty(raw, filament_slot + 1, keys)
}

pub(super) fn printer_dirty_slot(raw: &crate::project::raw_settings::ProjectSettingsRaw) -> usize {
    raw.get("filament_settings_id")
        .map_or(1, |value| value.len() + 1)
}

/// Slots sharing slot 1's selected filament preset (`PresetBundle.cpp:5955-5966`).
pub(super) fn matching_filament_slots(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
) -> Vec<usize> {
    let Some(value) = raw.get("filament_settings_id") else {
        return vec![0];
    };
    if value.len() == 0 {
        return vec![0];
    }
    let first = value.element(0).and_then(RawConfigValue::token);
    (0..value.len())
        .filter(|&slot| value.element(slot).and_then(RawConfigValue::token) == first)
        .collect()
}

pub(super) fn mark_matching_filament_dirty(
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
    keys: &[&str],
) -> Result<(), SliceError> {
    for slot in matching_filament_slots(raw) {
        mark_filament_dirty(raw, slot, keys)?;
    }
    Ok(())
}

/// The saved project options do not carry empty preset metadata groups; the
/// GUI's `full_config()` drops them before the G-code config block.
pub(crate) fn strip_empty_metadata_groups(
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
) {
    for key in [
        "inherits_group",
        "compatible_machine_expression_group",
        "compatible_process_expression_group",
    ] {
        let empty = raw.get(key).is_some_and(|value| {
            (0..value.len()).all(|index| {
                value
                    .element(index)
                    .and_then(RawConfigValue::token)
                    .is_none_or(|token| token.is_empty())
            })
        });
        if empty {
            raw.remove(key);
        }
    }
}

fn fold_object_translation(object: &mut super::ProjectObject, bed_center: [f64; 2]) {
    if object.volumes.len() != 1 || object.instances.len() != 1 {
        return;
    }
    let volume = &mut object.volumes[0];
    let matrix = volume.transform.to_column_major();
    if matrix[0] != 1.0
        || matrix[5] != 1.0
        || matrix[10] != 1.0
        || [1, 2, 4, 6, 8, 9].iter().any(|&slot| matrix[slot] != 0.0)
    {
        return;
    }
    let (min, max) = mesh_bounds(volume);
    if !min[0].is_finite() {
        return;
    }
    let center: [f64; 3] = std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5);
    let old_volume = volume.transform;
    let inverse =
        Transform3d::IDENTITY.pretranslated(Point3d::new(-center[0], -center[1], -center[2]));
    volume.transform = inverse;
    volume.mesh_preparation.init_shift = Point3d::new(0.0, 0.0, 0.0);
    volume.mesh_preparation.component = inverse;
    let combined = object.instances[0].transform.then(old_volume);
    let translation = combined.to_column_major();
    let transform = Transform3d::IDENTITY.pretranslated(Point3d::new(
        bed_center[0],
        bed_center[1],
        translation[14] + center[2],
    ));
    object.instances[0].transform = transform;
    for instance in &mut object.import_instances {
        instance.transform = transform;
    }
}

fn mesh_bounds(volume: &super::ProjectVolume) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for point in volume.mesh().vertices() {
        for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    (min, max)
}

impl Project {
    /// Project colour pairs follow `filament_colour` when the loaded project has
    /// no separate multi-color list.
    pub(crate) fn sync_calibration_filament_colours(&mut self) {
        let colours = self.settings.filament.gcode.filament_colour.clone();
        if colours.0.is_empty() {
            return;
        }
        let raw = &mut self.documents.project_settings_raw;
        let empty = raw.get("filament_multi_colour").is_none_or(|value| {
            (0..value.len()).all(|index| {
                value
                    .element(index)
                    .and_then(RawConfigValue::token)
                    .is_none_or(|token| token.is_empty())
            })
        });
        if empty {
            let values: Vec<String> = colours.0.clone();
            raw.insert_strings("filament_multi_colour", &values);
            if !raw.contains_key("filament_colour") {
                raw.insert_strings("filament_colour", &values);
            }
            self.settings.project.preset.filament_multi_colour = colours;
        }
    }
}

impl Project {
    /// `Plater::priv::load_model_objects` centers the fresh model around the
    /// origin and keeps only the bed placement on the instance. Fold a fresh
    /// volume translation into its instance so cut transforms match the GUI.
    pub(crate) fn fold_calibration_volume_translation(&mut self) {
        let area = &self.settings.printer.remaining.printable_area.0;
        let bed_center = if let Some(first) = area.first() {
            let (min_x, max_x, min_y, max_y) = area.iter().skip(1).fold(
                (first.x, first.x, first.y, first.y),
                |(min_x, max_x, min_y, max_y), point| {
                    (
                        min_x.min(point.x),
                        max_x.max(point.x),
                        min_y.min(point.y),
                        max_y.max(point.y),
                    )
                },
            );
            [(min_x + max_x) * 0.5, (min_y + max_y) * 0.5]
        } else {
            [0.0, 0.0]
        };
        for object in &mut self.objects {
            fold_object_translation(object, bed_center);
        }
    }

    /// `ModelObject::scale` (`Model.cpp:1950-1956`): scales each volume's
    /// transformation linear part, leaving the translation unchanged.
    pub(crate) fn scale_calibration_volume(&mut self, object: usize, factor: [f64; 3]) {
        let scale = Transform3d::from_rows([
            [factor[0], 0.0, 0.0, 0.0],
            [0.0, factor[1], 0.0, 0.0],
            [0.0, 0.0, factor[2], 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        for volume in &mut self.objects[object].volumes {
            volume.transform = volume.transform.then(scale);
            volume.mesh_preparation.component = volume.transform;
        }
    }

    pub(crate) fn refresh_calibration_settings(&mut self) -> Result<(), SliceError> {
        self.sync_calibration_filament_colours();
        let raw = self.documents.project_settings_raw.clone();
        self.apply_project_config(raw, &crate::ConfigOverrides::default(), false)
    }
}
