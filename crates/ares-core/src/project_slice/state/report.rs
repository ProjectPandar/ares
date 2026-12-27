// OrcaSlicer.cpp:6924–6932 reads these fields from the global print config.
pub(super) struct ReportConfig {
    triangle_count: usize,
    sliced_count: Option<u32>,
    layer_height: f32,
    wall_loops: i32,
    sparse_infill_density: f32,
}

impl ReportConfig {
    pub(super) fn from_settings(
        settings: &crate::ProjectSettings,
        triangle_count: usize,
        sliced_count: Option<u32>,
    ) -> Self {
        Self {
            triangle_count,
            sliced_count,
            layer_height: settings.process.object.layer_height.0 as f32,
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: settings.process.region.sparse_infill_density.0 as f32,
        }
    }

    pub(super) fn from_views(
        views: &crate::options::project_config_views::ProjectConfigViews,
        triangle_count: usize,
        sliced_count: Option<u32>,
    ) -> Self {
        Self {
            triangle_count,
            sliced_count,
            layer_height: crate::options::default_tolerance::given_f32(
                &views.given,
                "layer_height",
                views.full.process.object.layer_height.0,
            ),
            wall_loops: views.full.process.region.wall_loops.0,
            sparse_infill_density: crate::options::default_tolerance::given_f32(
                &views.given,
                "sparse_infill_density",
                views.full.process.region.sparse_infill_density.0,
            ),
        }
    }

    pub(super) fn write(&self, report: &mut crate::SlicedPlate) {
        report.triangle_count = self.triangle_count;
        report.sliced_count = self.sliced_count;
        self.write_config(report);
    }

    pub(super) fn write_config(&self, report: &mut crate::SlicedPlate) {
        report.layer_height = f64::from(self.layer_height);
        report.wall_loops = self.wall_loops;
        report.sparse_infill_density = f64::from(self.sparse_infill_density);
    }
}
