use ares_core::SlicedPlate;

use super::CliFailure;

#[cfg(target_os = "linux")]
fn completed_entries(
    plate: u32,
    report: &SlicedPlate,
    completed: &[(u32, SlicedPlate)],
) -> Vec<crate::result_json::SlicedPlateEntry> {
    if completed.is_empty() {
        return vec![crate::result_json::SlicedPlateEntry::from_plate(
            plate, report,
        )];
    }
    completed
        .iter()
        .map(|(id, plate)| crate::result_json::SlicedPlateEntry::from_plate(*id, plate))
        .collect()
}

#[cfg(target_os = "linux")]
fn completed_warnings(
    plate: u32,
    report: &SlicedPlate,
    completed: &[(u32, SlicedPlate)],
) -> Vec<crate::result_json::CliWarning> {
    if completed.is_empty() {
        return crate::result_json::slicing_warnings(plate, report.warnings.clone()).collect();
    }
    let mut warnings = Vec::new();
    for (id, plate) in completed {
        warnings.extend(crate::result_json::slicing_warnings(
            *id,
            plate.warnings.clone(),
        ));
    }
    warnings
}

impl CliFailure {
    pub(crate) fn slicedata_conflict_after_slice(
        #[cfg(target_os = "linux")] output: &std::path::Path,
        plate: u32,
        report: &SlicedPlate,
        completed: Vec<(u32, SlicedPlate)>,
    ) -> Self {
        let failure = Self::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
        );
        #[cfg(target_os = "linux")]
        let mut failure = failure;
        #[cfg(target_os = "linux")]
        if let Self::Family(family) = &mut failure {
            family.layer_height = report.layer_height;
            family.wall_loops = report.wall_loops;
            family.sparse_infill_density = report.sparse_infill_density;
            family
                .completed
                .extend(completed_entries(plate, report, &completed));
            family
                .warnings
                .extend(completed_warnings(plate, report, &completed));
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (plate, report, completed);
        failure
    }
}
