//! `GLVolumeCollection::get_selection_support_normal_z` (`3DScene.cpp:1161-1205`).

use crate::ProjectSettings;
use crate::options::ProcessSupportType;

/// `slope.normal_z` for the Overhangs view menu row on the composed configuration.
pub(crate) fn selection_support_normal_z(settings: &ProjectSettings) -> f64 {
    let object = &settings.process.object;
    let threshold = object.support_threshold_angle.0;
    let angle = if threshold > 0 {
        (f64::from((threshold + 1).min(89))).to_radians()
    } else if matches!(
        object.support_type,
        ProcessSupportType::TreeAuto | ProcessSupportType::TreeManual
    ) {
        30.0_f64.to_radians()
    } else {
        let layer_height = object.layer_height.0;
        let diameters = &settings.project.print.nozzle_diameter.0;
        let wall = settings.process.region.outer_wall_filament_id.0;
        let index = usize::try_from(wall.saturating_sub(1))
            .ok()
            .filter(|&index| wall > 0 && index < diameters.len())
            .unwrap_or(0);
        let nozzle = diameters[index].0;
        let region = &settings.process.region;
        let mut width = region.outer_wall_line_width.absolute_value(nozzle);
        if width <= 0.0 {
            width = object.line_width.absolute_value(nozzle);
        }
        if width <= 0.0 {
            width = nozzle;
        }
        let overlap = object.support_threshold_overlap.absolute_value(width);
        let offset = (width - overlap).max(0.0);
        if offset <= 1e-4 {
            89.0_f64.to_radians()
        } else {
            (layer_height / offset).atan()
        }
    };
    -angle.clamp(0.0, 89.0_f64.to_radians()).cos()
}

#[cfg(test)]
mod tests {
    use super::selection_support_normal_z;
    use crate::ProjectSettings;
    use crate::options::{FloatOrPercent, OrcaFloat, OrcaInt, Percent, ProcessSupportType};

    fn close(actual: f64, degrees: f64) {
        let want = -degrees.to_radians().cos();
        assert!(
            (actual - want).abs() < 1e-12,
            "{actual} != {want} ({degrees} deg)"
        );
    }

    #[test]
    fn support_normal_z_matches_the_original_thresholds_and_widths() {
        let mut settings = ProjectSettings::default();
        settings.process.object.support_threshold_angle = OrcaInt(30);
        close(selection_support_normal_z(&settings), 31.0);

        settings.process.object.support_threshold_angle = OrcaInt(0);
        settings.process.object.support_type = ProcessSupportType::TreeAuto;
        close(selection_support_normal_z(&settings), 30.0);

        settings.process.object.support_type = ProcessSupportType::NormalAuto;
        settings.process.object.layer_height = OrcaFloat(0.2);
        settings.process.object.support_threshold_overlap = FloatOrPercent::Percent(Percent(50.0));
        settings.process.region.outer_wall_filament_id = OrcaInt(0);
        settings.project.print.nozzle_diameter.0 = vec![OrcaFloat(0.6)];
        settings.process.region.outer_wall_line_width = FloatOrPercent::Float(0.45);
        // 0.6 mm nozzle must not fall back to 0.4 mm: offset 0.225 -> atan(0.2/0.225).
        close(
            selection_support_normal_z(&settings),
            (0.2_f64 / 0.225).atan().to_degrees(),
        );
        settings.project.print.nozzle_diameter.0 = vec![OrcaFloat(0.4)];
        close(
            selection_support_normal_z(&settings),
            (0.2_f64 / 0.225).atan().to_degrees(),
        );

        settings.project.print.nozzle_diameter.0 = vec![OrcaFloat(0.4), OrcaFloat(0.8)];
        settings.process.region.outer_wall_filament_id = OrcaInt(2);
        settings.process.region.outer_wall_line_width = FloatOrPercent::Percent(Percent(100.0));
        close(
            selection_support_normal_z(&settings),
            (0.2_f64 / 0.4).atan().to_degrees(),
        );

        settings.process.region.outer_wall_filament_id = OrcaInt(0);
        settings.process.region.outer_wall_line_width = FloatOrPercent::Float(0.0);
        settings.process.object.line_width = FloatOrPercent::Float(0.8);
        close(
            selection_support_normal_z(&settings),
            (0.2_f64 / 0.4).atan().to_degrees(),
        );

        settings.process.object.support_threshold_overlap = FloatOrPercent::Percent(Percent(100.0));
        close(selection_support_normal_z(&settings), 89.0);
    }
}
