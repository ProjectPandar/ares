use std::path::Path;

use super::{CliFailure, FamilyFailure};

pub(crate) enum StlExportFailure {
    Unsupported,
    Input,
    Output,
}

impl CliFailure {
    pub(crate) fn import_or_export_error(
        error: ares_core::SliceError,
        inputs: &[std::path::PathBuf],
        destination: &Path,
        #[cfg(target_os = "linux")] report: &Path,
    ) -> Self {
        #[cfg(target_os = "linux")]
        let report_path = report;
        #[cfg(not(target_os = "linux"))]
        let report_path = destination;
        if matches!(error, ares_core::SliceError::FileListInvalidOrder) {
            return CliFailure::invalid_file_list_order(report_path);
        }
        if matches!(
            error,
            ares_core::SliceError::InvalidPresetFile(_) | ares_core::SliceError::PresetAdmission(_)
        ) {
            return crate::failure::slice_error_to_failure(
                error,
                report_path,
                #[cfg(target_os = "linux")]
                0,
            );
        }
        if let Some(detail) = Self::model_import_detail(&error)
            && let [input] = inputs
            && matches!(crate::input_extension(input).as_deref(), Some("3mf"))
        {
            return Self::invalid_model_input_detail(
                input,
                #[cfg(target_os = "linux")]
                report,
                detail.to_owned(),
            );
        }
        if matches!(error, ares_core::SliceError::ModelRead(_))
            && let Some(input) = crate::project_checks::unreadable_stl(inputs)
        {
            return Self::invalid_model_input(
                input,
                #[cfg(target_os = "linux")]
                report,
            );
        }
        if let ares_core::SliceError::ModelRead(inner) = &error
            && let Some(input) = inputs.iter().find(|input| {
                !matches!(
                    crate::input_extension(input).as_deref(),
                    Some("stl" | "oltp" | "3mf" | "obj" | "amf" | "drc")
                )
            })
        {
            return Self::invalid_model_input_detail(
                input,
                #[cfg(target_os = "linux")]
                report,
                inner.to_string(),
            );
        }
        if matches!(error, ares_core::SliceError::ModelRead(_))
            && let [input] = inputs
            && matches!(
                crate::input_extension(input).as_deref(),
                Some("stl" | "3mf")
            )
        {
            return Self::invalid_model_input(
                input,
                #[cfg(target_os = "linux")]
                report,
            );
        }
        Self::project_export_with_destination(report_path, destination, false, error.to_string())
    }

    pub(crate) fn is_3mf_write_failure(&self) -> bool {
        matches!(self, Self::Family(failure) if failure.return_code == -13)
    }

    pub(crate) fn project_export_with_destination(
        report: &Path,
        destination: &Path,
        invalid_arguments: bool,
        detail: String,
    ) -> Self {
        #[cfg(not(target_os = "linux"))]
        let _ = report;
        let (return_code, message) = if invalid_arguments {
            (-2, "Invalid parameters to the slicer.")
        } else {
            (-13, "Failed exporting 3mf files.")
        };
        let stderr = if invalid_arguments {
            format!("{message} {detail}\n")
        } else {
            format!(
                "Project export to {} failed\n{message} {detail}\n",
                destination.display()
            )
        };
        Self::export_failure(
            #[cfg(target_os = "linux")]
            report,
            (return_code, message),
            stderr,
        )
    }

    pub(crate) fn project_export(report: &Path, invalid_arguments: bool, detail: String) -> Self {
        Self::project_export_with_destination(report, report, invalid_arguments, detail)
    }

    pub(crate) fn project_export_empty(report: &Path, destination: &Path) -> Self {
        #[cfg(not(target_os = "linux"))]
        let _ = report;
        Self::export_failure(
            #[cfg(target_os = "linux")]
            report,
            (-13, "Failed exporting 3mf files."),
            format!("Project export to {} failed\n", destination.display()),
        )
    }

    pub(crate) fn stl_export(
        #[cfg(target_os = "linux")] output: &Path,
        error: StlExportFailure,
        detail: String,
    ) -> Self {
        let (code, message) = match error {
            StlExportFailure::Unsupported => (-2, "Invalid parameters to the slicer."),
            StlExportFailure::Input => {
                (-6, "The input model file to the slicer can not be parsed.")
            }
            StlExportFailure::Output => (-11, "Failed exporting STL files."),
        };
        Self::export_failure(
            #[cfg(target_os = "linux")]
            output,
            (code, message),
            format!("{message} {detail}\n"),
        )
    }

    pub(crate) fn stl_export_output_directory(output: &Path) -> Self {
        #[cfg(not(target_os = "linux"))]
        let _ = output;
        Self::export_failure(
            #[cfg(target_os = "linux")]
            output,
            (-11, "Failed exporting STL files."),
            "Could not create output directory for STL export\n".to_owned(),
        )
    }

    pub(crate) fn export_failure(
        #[cfg(target_os = "linux")] output: &Path,
        result: (i32, &'static str),
        stderr: String,
    ) -> Self {
        Self::Family(Box::new(FamilyFailure {
            return_code: result.0,
            #[cfg(target_os = "linux")]
            plate_index: 0,
            #[cfg(target_os = "linux")]
            layer_height: 0.0,
            #[cfg(target_os = "linux")]
            wall_loops: 0,
            #[cfg(target_os = "linux")]
            sparse_infill_density: 0.0,
            #[cfg(target_os = "linux")]
            error_string: result.1.to_owned(),
            upward_machines: Vec::new(),
            downward_machines: Vec::new(),
            #[cfg(target_os = "linux")]
            warnings: Vec::new(),
            #[cfg(target_os = "linux")]
            plate_warning: None,
            #[cfg(target_os = "linux")]
            completed: Vec::new(),
            stderr,
            #[cfg(target_os = "linux")]
            output: output.to_owned(),
        }))
    }
}
