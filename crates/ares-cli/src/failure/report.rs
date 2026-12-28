use super::*;

mod plate_metadata;

impl CliFailure {
    pub(crate) fn assembly(
        error: ares_core::AssemblyError,
        #[cfg(target_os = "linux")] output: &Path,
    ) -> Self {
        Self::Family(Box::new(FamilyFailure {
            return_code: error.return_code(),
            #[cfg(target_os = "linux")]
            plate_index: 0,
            #[cfg(target_os = "linux")]
            layer_height: 0.0,
            #[cfg(target_os = "linux")]
            wall_loops: 0,
            #[cfg(target_os = "linux")]
            sparse_infill_density: 0.0,
            #[cfg(target_os = "linux")]
            error_string: error.error_string().to_owned(),
            upward_machines: Vec::new(),
            downward_machines: Vec::new(),
            #[cfg(target_os = "linux")]
            warnings: Vec::new(),
            #[cfg(target_os = "linux")]
            plate_warning: None,
            #[cfg(target_os = "linux")]
            completed: Vec::new(),
            stderr: format!("{error}\n"),
            #[cfg(target_os = "linux")]
            output: output.to_owned(),
        }))
    }
}

impl From<io::Error> for CliFailure {
    fn from(error: io::Error) -> Self {
        Self::Legacy(Box::new(error))
    }
}

impl From<serde_json::Error> for CliFailure {
    fn from(error: serde_json::Error) -> Self {
        Self::Legacy(Box::new(error))
    }
}

impl CliFailure {
    pub(crate) fn with_stderr(mut self, stderr: String) -> Self {
        if let Self::Family(family) = &mut self {
            family.stderr = stderr;
        }
        self
    }

    pub(super) fn triangle_count_exceeds_limit(
        _output: &Path,
        #[cfg(target_os = "linux")] plate_index: u32,
    ) -> Self {
        Self::Family(Box::new(FamilyFailure {
            return_code: -59,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height: 0.0,
            #[cfg(target_os = "linux")]
            wall_loops: 0,
            #[cfg(target_os = "linux")]
            sparse_infill_density: 0.0,
            #[cfg(target_os = "linux")]
            error_string: "Triangle count of single plate exceeds the limit. Please simplify the model and try to upload again.".to_owned(),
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
            output: _output.to_owned(),
        }))
    }

    pub(crate) fn invalid_preset_file(_output: &Path) -> Self {
        Self::Family(Box::new(FamilyFailure {
            return_code: -5,
            #[cfg(target_os = "linux")]
            plate_index: 0,
            #[cfg(target_os = "linux")]
            layer_height: 0.0,
            #[cfg(target_os = "linux")]
            wall_loops: 0,
            #[cfg(target_os = "linux")]
            sparse_infill_density: 0.0,
            #[cfg(target_os = "linux")]
            error_string: "The input preset file is invalid and can not be parsed.".to_owned(),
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
            output: _output.to_owned(),
        }))
    }

    pub(crate) fn strict_no_check(#[cfg(target_os = "linux")] output: &Path) -> Self {
        Self::Family(Box::new(FamilyFailure {
            return_code: -2,
            #[cfg(target_os = "linux")]
            plate_index: 0,
            #[cfg(target_os = "linux")]
            layer_height: 0.0,
            #[cfg(target_os = "linux")]
            wall_loops: 0,
            #[cfg(target_os = "linux")]
            sparse_infill_density: 0.0,
            #[cfg(target_os = "linux")]
            error_string: "Invalid parameters to the slicer.".to_owned(),
            upward_machines: Vec::new(),
            downward_machines: Vec::new(),
            #[cfg(target_os = "linux")]
            warnings: Vec::new(),
            #[cfg(target_os = "linux")]
            plate_warning: None,
            #[cfg(target_os = "linux")]
            completed: Vec::new(),
            stderr: "--strict cannot be combined with --no-check\n".to_owned(),
            #[cfg(target_os = "linux")]
            output: output.to_owned(),
        }))
    }

    pub(crate) fn statistics_write(
        _plate: u32,
        _report: &ares_core::SlicedPlate,
        #[cfg(target_os = "linux")] output: &Path,
    ) -> Self {
        Self::Family(Box::new(FamilyFailure {
            return_code: -25,
            #[cfg(target_os = "linux")]
            plate_index: _plate,
            #[cfg(target_os = "linux")]
            layer_height: _report.layer_height,
            #[cfg(target_os = "linux")]
            wall_loops: _report.wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density: _report.sparse_infill_density,
            #[cfg(target_os = "linux")]
            error_string: "Failed exporting the G-code statistics.".to_owned(),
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

    pub(crate) fn model_import_detail(error: &ares_core::SliceError) -> Option<&str> {
        match error {
            ares_core::SliceError::EmbeddedPresetIni(detail)
            | ares_core::SliceError::ModelConfigParse(detail) => Some(detail.as_str()),
            ares_core::SliceError::ModelRead(inner) => Self::model_import_detail(inner),
            ares_core::SliceError::InvalidInput(message) => message
                .strip_prefix("invalid project custom G-codes per layer XML: ")
                .or_else(|| {
                    message.strip_prefix("invalid project layer configuration ranges XML: ")
                })
                .or_else(|| message.strip_prefix("invalid project cut information XML: ")),
            _ => None,
        }
    }

    pub(crate) fn positional_project_load_error(
        error: ares_core::SliceError,
        input: &Path,
        output: &Path,
        #[cfg(target_os = "linux")] plate: u32,
    ) -> Self {
        if let Some(detail) = Self::model_import_detail(&error) {
            return Self::invalid_model_input_detail(
                input,
                #[cfg(target_os = "linux")]
                output,
                detail.to_owned(),
            );
        }
        match error {
            ares_core::SliceError::ModelRead(_) => Self::invalid_model_input(
                input,
                #[cfg(target_os = "linux")]
                output,
            ),
            error => slice_error_to_failure(
                error,
                output,
                #[cfg(target_os = "linux")]
                plate,
            ),
        }
    }

    pub(crate) fn invalid_model_input(
        input: &Path,
        #[cfg(target_os = "linux")] output: &Path,
    ) -> Self {
        Self::invalid_model_input_detail(
            input,
            #[cfg(target_os = "linux")]
            output,
            "Loading of a model file failed.".to_owned(),
        )
    }

    pub(crate) fn invalid_model_input_detail(
        input: &Path,
        #[cfg(target_os = "linux")] output: &Path,
        detail: String,
    ) -> Self {
        // Model::read_from_file throws the model-load detail (Model.cpp:493–498);
        // the CLI adds the input path and returns CLI_DATA_FILE_ERROR (OrcaSlicer.cpp:1999–2002).
        Self::Family(Box::new(FamilyFailure {
            return_code: -6,
            #[cfg(target_os = "linux")]
            plate_index: 0,
            #[cfg(target_os = "linux")]
            layer_height: 0.0,
            #[cfg(target_os = "linux")]
            wall_loops: 0,
            #[cfg(target_os = "linux")]
            sparse_infill_density: 0.0,
            #[cfg(target_os = "linux")]
            error_string: "The input model file to the slicer can not be parsed.".to_owned(),
            upward_machines: Vec::new(),
            downward_machines: Vec::new(),
            #[cfg(target_os = "linux")]
            warnings: Vec::new(),
            #[cfg(target_os = "linux")]
            plate_warning: None,
            #[cfg(target_os = "linux")]
            completed: Vec::new(),
            stderr: format!("{}: {detail}\n", input.display()),
            #[cfg(target_os = "linux")]
            output: output.to_owned(),
        }))
    }
}

#[cfg(target_os = "linux")]
impl CliFailure {
    pub(crate) fn with_slicing_warnings(
        mut self,
        plate: u32,
        warnings: Vec<ares_core::PrintWarning>,
    ) -> Self {
        if let Self::Family(family) = &mut self {
            family
                .warnings
                .extend(crate::result_json::slicing_warnings(plate, warnings));
        }
        self
    }
}

impl CliFailure {
    /// `OrcaSlicer.cpp:7036–7039`: the report uses the validator's text, not the exit-code text.
    #[cfg(target_os = "linux")]
    pub(crate) fn with_validation_detail(mut self, detail: Option<String>) -> Self {
        if let (Self::Family(family), Some(detail)) = (&mut self, detail) {
            family.error_string = detail;
        }
        self
    }

    pub(crate) fn invalid_slice_selection(#[cfg(target_os = "linux")] output: &Path) -> Self {
        Self::slice_action_failure(
            #[cfg(target_os = "linux")]
            output,
            #[cfg(target_os = "linux")]
            0,
            -2,
            #[cfg(target_os = "linux")]
            "Invalid parameters to the slicer.",
            String::new(),
        )
    }

    pub(crate) fn slice_export_error(
        #[cfg(target_os = "linux")] output: &Path,
        #[cfg(target_os = "linux")] plate: u32,
        error: io::Error,
    ) -> Self {
        Self::slice_action_failure(
            #[cfg(target_os = "linux")]
            output,
            #[cfg(target_os = "linux")]
            plate,
            -100,
            #[cfg(target_os = "linux")]
            "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.",
            format!("{error}\n"),
        )
    }

    fn slice_action_failure(
        #[cfg(target_os = "linux")] output: &Path,
        #[cfg(target_os = "linux")] plate_index: u32,
        return_code: i32,
        #[cfg(target_os = "linux")] error_string: &'static str,
        stderr: String,
    ) -> Self {
        Self::Family(Box::new(FamilyFailure {
            return_code,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height: 0.0,
            #[cfg(target_os = "linux")]
            wall_loops: 0,
            #[cfg(target_os = "linux")]
            sparse_infill_density: 0.0,
            #[cfg(target_os = "linux")]
            error_string: error_string.to_owned(),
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

    #[cfg(target_os = "linux")]
    pub(crate) fn with_plate_batch(
        mut self,
        plate: u32,
        report: ares_core::SlicedPlate,
        completed: Vec<(u32, ares_core::SlicedPlate)>,
    ) -> Self {
        if let Self::Family(family) = &mut self {
            if matches!(
                family.return_code,
                -2 | -50 | -52 | -59 | -60 | -66 | -68 | -69 | -100
            ) && (report.layer_height != 0.0
                || report.wall_loops != 0
                || report.sparse_infill_density != 0.0)
            {
                family.layer_height = report.layer_height;
                family.wall_loops = report.wall_loops;
                family.sparse_infill_density = report.sparse_infill_density;
            }
            let warnings = std::mem::take(&mut family.warnings);
            for (id, report) in completed {
                family
                    .completed
                    .push(crate::result_json::SlicedPlateEntry::from_plate(
                        id, &report,
                    ));
                family
                    .warnings
                    .extend(crate::result_json::slicing_warnings(id, report.warnings));
            }
            family.warnings.extend(warnings);
            family
                .warnings
                .extend(crate::result_json::slicing_warnings(plate, report.warnings));
        }
        self
    }
}
