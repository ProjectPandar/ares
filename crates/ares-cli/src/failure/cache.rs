use super::*;

impl CliFailure {
    pub(crate) fn export_slicedata_failure(
        #[cfg(target_os = "linux")] output: &Path,
        #[cfg(target_os = "linux")] plate: u32,
        report: &ares_core::SlicedPlate,
    ) -> Self {
        #[cfg(not(target_os = "linux"))]
        let _ = report;
        Self::Family(Box::new(FamilyFailure {
            return_code: -53,
            #[cfg(target_os = "linux")]
            plate_index: plate,
            #[cfg(target_os = "linux")]
            layer_height: report.layer_height,
            #[cfg(target_os = "linux")]
            wall_loops: report.wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density: report.sparse_infill_density,
            #[cfg(target_os = "linux")]
            error_string: "Failed creating directory when exporting cache data.".to_owned(),
            upward_machines: Vec::new(),
            downward_machines: Vec::new(),
            #[cfg(target_os = "linux")]
            warnings: Vec::new(),
            #[cfg(target_os = "linux")]
            plate_warning: None,
            #[cfg(target_os = "linux")]
            completed: Vec::new(),
            stderr: String::new(),
            #[cfg(target_os = "linux")]
            output: output.to_owned(),
        }))
    }
}
