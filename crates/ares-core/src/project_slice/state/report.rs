// OrcaSlicer.cpp:6924–6932 reads these fields from the global print config.
pub(crate) struct ReportConfig {
    triangle_count: usize,
    sliced_count: Option<u32>,
    layer_height: f32,
    wall_loops: i32,
    sparse_infill_density: f32,
}

impl ReportConfig {
    pub(super) fn from_project(
        project: &crate::Project,
        triangle_count: usize,
        sliced_count: Option<u32>,
    ) -> Self {
        let (layer_height, wall_loops, sparse_infill_density) = project.report_settings();
        Self {
            triangle_count,
            sliced_count,
            layer_height,
            wall_loops,
            sparse_infill_density,
        }
    }

    pub(super) fn write(&self, report: &mut crate::SlicedPlate) {
        report.triangle_count = self.triangle_count;
        report.sliced_count = self.sliced_count;
        report.layer_height = f64::from(self.layer_height);
        report.wall_loops = self.wall_loops;
        report.sparse_infill_density = f64::from(self.sparse_infill_density);
    }
}

/// `OrcaSlicer.cpp:6926–6932`: copy the global print config into the CLI report
/// after the refusal checks and before the per-plate config is applied.
pub(super) fn fill_report_config(project: &crate::Project, report: &mut crate::SlicedPlate) {
    let (layer_height, wall_loops, sparse_infill_density) = project.report_settings();
    report.layer_height = f64::from(layer_height);
    report.wall_loops = wall_loops;
    report.sparse_infill_density = f64::from(sparse_infill_density);
}
