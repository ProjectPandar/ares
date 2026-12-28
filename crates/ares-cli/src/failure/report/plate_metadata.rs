#[cfg(target_os = "linux")]
use super::CliFailure;

#[cfg(target_os = "linux")]
impl CliFailure {
    pub(crate) fn with_plate_metadata(
        mut self,
        plate: u32,
        report: &ares_core::SlicedPlate,
    ) -> Self {
        if let Self::Family(family) = &mut self
            && matches!(
                family.return_code,
                -2 | -50 | -52 | -59 | -60 | -68 | -69 | -100
            )
        {
            family.plate_index = plate;
            family.layer_height = report.layer_height;
            family.wall_loops = report.wall_loops;
            family.sparse_infill_density = report.sparse_infill_density;
        }
        self
    }
}
