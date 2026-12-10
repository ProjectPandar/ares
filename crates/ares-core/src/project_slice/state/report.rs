use crate::{Project, SliceError};

use super::inside_triangle_count;
// OrcaSlicer.cpp:6924–6932 reads these fields from the global print config.
pub(super) struct ReportConfig {
    layer_height: f32,
    wall_loops: i32,
    sparse_infill_density: f32,
}

impl ReportConfig {
    pub(super) fn from_settings(settings: &crate::ProjectSettings) -> Self {
        Self {
            layer_height: settings.process.object.layer_height.0 as f32,
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: settings.process.region.sparse_infill_density.0 as f32,
        }
    }

    pub(super) fn write(
        &self,
        project: &Project,
        report: &mut crate::SlicedPlate,
    ) -> Result<(), SliceError> {
        report.triangle_count = inside_triangle_count(project, 0)?;
        report.layer_height = f64::from(self.layer_height);
        report.wall_loops = self.wall_loops;
        report.sparse_infill_density = f64::from(self.sparse_infill_density);
        Ok(())
    }
}
