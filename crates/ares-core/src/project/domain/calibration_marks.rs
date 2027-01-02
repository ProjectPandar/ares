//! Calibration helpers: project colours and model placement.

use super::{Point3d, Project, Transform3d};
use crate::project::raw_settings::RawConfigValue;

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

    /// `Plater::priv::load_model_objects` centers the fresh model around the
    /// origin and keeps only the bed placement on the instance.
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

    pub(crate) fn refresh_calibration_settings(&mut self) -> Result<(), crate::SliceError> {
        self.sync_calibration_filament_colours();
        let raw = self.documents.project_settings_raw.clone();
        self.apply_project_config(raw, &crate::ConfigOverrides::default(), false)
    }
}
