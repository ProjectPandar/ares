use super::FamilyFailure;

impl FamilyFailure {
    pub(super) fn flush_and_exit(self, #[cfg(target_os = "linux")] strict_mode: bool) -> ! {
        #[cfg(target_os = "linux")]
        println!("run found error, return {}, exit...", self.return_code);
        #[cfg(not(target_os = "linux"))]
        println!("run found error, exit");
        eprint!("{}", self.stderr);
        #[cfg(target_os = "linux")]
        let _ = self.record_exit_reason(strict_mode);
        std::process::exit(self.return_code);
    }

    pub(super) fn flush_and_exit_without_result(self) -> ! {
        #[cfg(target_os = "linux")]
        println!("run found error, return {}, exit...", self.return_code);
        #[cfg(not(target_os = "linux"))]
        println!("run found error, exit");
        eprint!("{}", self.stderr);
        std::process::exit(self.return_code);
    }

    /// `record_exit_reson` with the family's fields (`OrcaSlicer.cpp:535-586`).
    #[cfg(target_os = "linux")]
    fn record_exit_reason(&self, strict_mode: bool) -> Result<(), serde_json::Error> {
        let plate_warning =
            self.plate_warning
                .as_ref()
                .map(|message| crate::result_json::SlicedPlateEntry {
                    id: self.plate_index,
                    sliced_time: 0,
                    triangle_count: 0,
                    warning_message: message.clone(),
                });
        let sliced_plates = self
            .completed
            .iter()
            .cloned()
            .chain(plate_warning)
            .collect::<Vec<_>>();
        crate::result_json::ResultJson {
            return_code: self.return_code,
            error_string: &self.error_string,
            plate_index: self.plate_index,
            layer_height: self.layer_height,
            wall_loops: self.wall_loops,
            sparse_infill_density: self.sparse_infill_density,
            strict_mode,
            upward_machines: &self.upward_machines,
            downward_machines: &self.downward_machines,
            sliced_count: None,
            sliced_plates: sliced_plates.as_slice(),
            warnings: &self.warnings,
        }
        .write(&self.output)
    }
}

pub(crate) fn validate_cli_config(overrides: &ares_core::ConfigOverrides) {
    // OrcaSlicer.cpp:8244–8248 returns to CLI::run, which exits -2 at :1329–1332.
    if let Err(error) = overrides.validate_cli_config() {
        crate::args::parse_errors::report_cli_string_error(&error);
        eprintln!("Params in command line error: \n{error}\nsetup params error");
        std::process::exit(-2);
    }
}

/// The stderr lines of `cli_report_config_substitutions` (`OrcaSlicer.cpp:525-527`).
pub(crate) fn substitution_warnings(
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
