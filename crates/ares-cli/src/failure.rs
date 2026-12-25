#[cfg(target_os = "linux")]
use std::path::PathBuf;
use std::{error::Error, io, path::Path};

mod cache;
mod export;
mod time_limit;
pub(super) use export::StlExportFailure;

/// CLI failure reporting mirrors the upstream adapter: family failures run
/// `flush_and_exit` (`OrcaSlicer.cpp:396-411` — the stdout line and the
/// negative return, which becomes the POSIX exit 256+n) plus
/// `record_exit_reson` (`:416-460`, Linux-only result.json); every other
/// error keeps Rust's original `Error: <Debug>` + exit 1 shape.
pub(super) enum CliFailure {
    Family(Box<FamilyFailure>),
    Legacy(Box<dyn Error>),
}

// Upstream result metadata is only consumed on Linux (OrcaSlicer.cpp:416-460).
pub(super) struct FamilyFailure {
    return_code: i32,
    #[cfg(target_os = "linux")]
    plate_index: u32,
    #[cfg(target_os = "linux")]
    layer_height: f64,
    #[cfg(target_os = "linux")]
    wall_loops: i32,
    #[cfg(target_os = "linux")]
    sparse_infill_density: f64,
    #[cfg(target_os = "linux")]
    error_string: String,
    upward_machines: Vec<String>,
    downward_machines: Vec<String>,
    #[cfg(target_os = "linux")]
    warnings: Vec<crate::result_json::CliWarning>,
    #[cfg(target_os = "linux")]
    plate_warning: Option<String>,
    #[cfg(target_os = "linux")]
    completed: Vec<crate::result_json::SlicedPlateEntry>,
    stderr: String,
    #[cfg(target_os = "linux")]
    output: PathBuf,
}

impl CliFailure {
    pub(crate) fn refusal(message: String) -> Self {
        Self::Legacy(Box::new(io::Error::other(message)))
    }

    /// `CLI_CONFIG_FILE_ERROR`: global configuration admission before plate selection.
    pub(super) fn config_file_error(
        #[cfg(target_os = "linux")] output: &Path,
        stderr: String,
    ) -> Self {
        Self::admission_error(
            #[cfg(target_os = "linux")]
            output,
            stderr,
            -5,
            #[cfg(target_os = "linux")]
            0,
            "The input preset file is invalid and can not be parsed.",
        )
    }

    /// `CLI_FILELIST_INVALID_ORDER` (`Utils.hpp:45`, `OrcaSlicer.cpp:1759-1766`).
    pub(super) fn invalid_file_list_order(_output: &Path) -> Self {
        Self::admission_error(
            #[cfg(target_os = "linux")]
            _output,
            String::new(),
            -4,
            #[cfg(target_os = "linux")]
            0,
            "File list order to the slicer is invalid. Please make sure the 3mf in the first place.",
        )
    }

    fn preset_admission(_output: &Path, reason: ares_core::PresetAdmissionError) -> Self {
        Self::config_file_error(
            #[cfg(target_os = "linux")]
            _output,
            format!(
                "operator(): can not resolve preset {}: {reason}\n",
                reason.source
            ),
        )
    }

    pub(super) fn invalid_parameters(
        #[cfg(target_os = "linux")] output: &Path,
        stderr: String,
    ) -> Self {
        Self::admission_error(
            #[cfg(target_os = "linux")]
            output,
            stderr,
            -2,
            #[cfg(target_os = "linux")]
            0,
            "Invalid parameters to the slicer.",
        )
    }

    pub(super) fn empty_selected_import(
        input: &Path,
        _output: &Path,
        error: ares_core::SliceError,
    ) -> Self {
        let path = crate::positional_warnings::resolve_input(input);
        Self::admission_error(
            #[cfg(target_os = "linux")]
            _output,
            format!("{}: {error}\n", path.display()),
            -6,
            #[cfg(target_os = "linux")]
            0,
            "The input model file to the slicer can not be parsed.",
        )
    }

    pub(super) fn selected_project_error(
        error: ares_core::SliceError,
        output: &Path,
        (plate, saved): (u32, bool),
    ) -> Self {
        // OrcaSlicer.cpp:6891–6907 reports this Manual assignment before tool ordering.
        if saved
            && matches!(
                error,
                ares_core::SliceError::FilamentHeadGrouping {
                    mode: ares_core::ProjectFilamentMapMode::Manual,
                    ..
                }
            )
        {
            return Self::admission_error(
                #[cfg(target_os = "linux")]
                output,
                String::new(),
                -68,
                #[cfg(target_os = "linux")]
                plate,
                "Some filaments cannot be printed on the extruder mapped to.",
            );
        }
        #[cfg(not(target_os = "linux"))]
        let _ = plate;
        slice_error_to_failure_staged(
            error,
            output,
            #[cfg(target_os = "linux")]
            plate,
        )
    }

    pub(super) fn admission_error(
        #[cfg(target_os = "linux")] output: &Path,
        stderr: String,
        return_code: i32,
        #[cfg(target_os = "linux")] plate_index: u32,
        _error_string: impl Into<String>,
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
            error_string: _error_string.into(),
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

    pub(super) fn modified_printable_size(
        #[cfg(target_os = "linux")] output: &Path,
        width: i32,
        depth: i32,
        height: i32,
    ) -> Self {
        let error = format!(
            "Printer Settings: the printable size {{{width}, {depth}, {height}}} exceeds the default size."
        );
        Self::admission_error(
            #[cfg(target_os = "linux")]
            output,
            format!("{error}\n"),
            -23,
            #[cfg(target_os = "linux")]
            0,
            error,
        )
    }

    pub(super) fn missing_input(input: &Path, #[cfg(target_os = "linux")] output: &Path) -> Self {
        Self::Family(Box::new(FamilyFailure {
            return_code: -3,
            #[cfg(target_os = "linux")]
            plate_index: 0,
            #[cfg(target_os = "linux")]
            layer_height: 0.0,
            #[cfg(target_os = "linux")]
            wall_loops: 0,
            #[cfg(target_os = "linux")]
            sparse_infill_density: 0.0,
            #[cfg(target_os = "linux")]
            error_string: "The input files to the slicer are not found.".to_owned(),
            upward_machines: Vec::new(),
            downward_machines: Vec::new(),
            #[cfg(target_os = "linux")]
            warnings: Vec::new(),
            #[cfg(target_os = "linux")]
            plate_warning: None,
            #[cfg(target_os = "linux")]
            completed: Vec::new(),
            stderr: format!("No such file: {}\n", input.display()),
            #[cfg(target_os = "linux")]
            output: output.to_owned(),
        }))
    }

    pub(super) fn with_upward_report(mut self, upward: Vec<String>) -> Self {
        if let Self::Family(family) = &mut self {
            family.upward_machines = upward;
        }
        self
    }

    pub(super) fn with_downward_report(mut self, downward: Vec<String>) -> Self {
        if let Self::Family(family) = &mut self {
            family.downward_machines = downward;
        }
        self
    }

    pub(super) fn downward_missing(input: &Path, _output: &Path) -> Self {
        Self::Family(Box::new(FamilyFailure {
            return_code: -3,
            #[cfg(target_os = "linux")]
            plate_index: 0,
            #[cfg(target_os = "linux")]
            layer_height: 0.0,
            #[cfg(target_os = "linux")]
            wall_loops: 0,
            #[cfg(target_os = "linux")]
            sparse_infill_density: 0.0,
            #[cfg(target_os = "linux")]
            error_string: "The input files to the slicer are not found.".to_owned(),
            upward_machines: Vec::new(),
            downward_machines: Vec::new(),
            #[cfg(target_os = "linux")]
            warnings: Vec::new(),
            #[cfg(target_os = "linux")]
            plate_warning: None,
            #[cfg(target_os = "linux")]
            completed: Vec::new(),
            stderr: format!(
                "operator(): can not find setting file: {}\n",
                input.display()
            ),
            #[cfg(target_os = "linux")]
            output: _output.to_owned(),
        }))
    }

    pub(super) fn downward_config(_output: &Path) -> Self {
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

    /// `cli_report_config_substitutions` (`OrcaSlicer.cpp:520-534`) after the 3MF load (`:1992`):
    /// the stderr lines precede the family's own, and result.json records each substitution. The
    /// post_process rejection (`:1806`) comes before the report and carries none.
    #[cfg(target_os = "linux")]
    pub(super) fn with_load_warnings(
        mut self,
        output: PathBuf,
        mut warnings: Vec<crate::result_json::CliWarning>,
        strict_mode: bool,
    ) -> Self {
        match &mut self {
            Self::Family(family) => {
                warnings.append(&mut family.warnings);
                family.warnings = warnings;
                family.output = output;
            }
            Self::Legacy(error) => crate::result_json::write_action_result(
                &output,
                (1, &error.to_string()),
                (0, strict_mode),
                &[],
                &warnings,
            ),
        }
        self
    }

    pub(super) fn report(self, #[cfg(target_os = "linux")] strict_mode: bool) -> ! {
        match self {
            Self::Family(failure) => failure.flush_and_exit(
                #[cfg(target_os = "linux")]
                strict_mode,
            ),
            Self::Legacy(error) => {
                eprintln!("Error: {error}");
                std::process::exit(1);
            }
        }
    }

    /// Same refusal output and exit code as `report`, without a result.json
    /// (`resident_slice` admission refuses before the session writes anything).
    pub(super) fn report_without_result(self) -> ! {
        match self {
            Self::Family(failure) => failure.flush_and_exit_without_result(),
            Self::Legacy(error) => {
                eprintln!("Error: {error}");
                std::process::exit(1);
            }
        }
    }
}

mod exit;
mod mapping;
mod preset_stages;
mod report;
mod slicedata;
pub(crate) mod slicing;
mod technology;
pub(super) use mapping::{
    mixed_filament_load_failure, slice_error_to_failure, slice_error_to_failure_staged,
};
pub(crate) use preset_stages::{is_preset_stage_error, preset_stage_failure};
pub(crate) use technology::{
    filament_technology_failure, reject_technology_mismatch, technology_without_presets,
};

pub(crate) fn validate_cli_config(overrides: &ares_core::ConfigOverrides) {
    // OrcaSlicer.cpp:8244–8248 returns to CLI::run, which exits -2 at :1329–1332.
    if let Err(error) = overrides.validate_cli_config() {
        crate::args::parse_errors::report_cli_string_error(&error);
        eprintln!("Params in command line error: \n{error}\nsetup params error");
        std::process::exit(-2);
    }
}

/// The stderr lines of `cli_report_config_substitutions` (`OrcaSlicer.cpp:525-527`).
pub(super) fn substitution_warnings(
    file: &str,
    substitutions: &[ares_core::ConfigSubstitution],
) -> String {
    substitutions
        .iter()
        .map(|substitution| {
            format!(
                "warning: {file}: value \"{}\" for {} is not valid, using \"{}\" instead\n",
                substitution.old_value, substitution.key, substitution.new_value
            )
        })
        .collect()
}
