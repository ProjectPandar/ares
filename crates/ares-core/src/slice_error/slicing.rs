use super::SliceError;

impl SliceError {
    pub(crate) fn bed_exclude_covers_bed(
        settings: &crate::ProjectSettings,
        plate_index: u32,
    ) -> Self {
        Self::BedExcludeCoversBed {
            plate_index,
            layer_height: f64::from(settings.process.object.layer_height.0 as f32),
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: f64::from(
                settings.process.region.sparse_infill_density.0 as f32,
            ),
        }
    }

    pub(crate) fn nonfinite_feedrate(settings: &crate::ProjectSettings, plate_index: u32) -> Self {
        Self::NonFiniteFeedrate {
            plate_index,
            layer_height: f64::from(settings.process.object.layer_height.0 as f32),
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: f64::from(
                settings.process.region.sparse_infill_density.0 as f32,
            ),
        }
    }

    pub(crate) fn slicing(
        settings: &crate::ProjectSettings,
        plate_index: u32,
        message: impl Into<String>,
        export_started: bool,
    ) -> Self {
        Self::Slicing {
            message: message.into(),
            plate_index,
            layer_height: f64::from(settings.process.object.layer_height.0 as f32),
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: f64::from(
                settings.process.region.sparse_infill_density.0 as f32,
            ),
            export_started,
        }
    }
}
