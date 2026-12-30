use super::DiagnosticLog;

impl DiagnosticLog {
    pub(crate) fn preset_option_failure(&mut self, error: &ares_core::SliceError) {
        let ares_core::SliceError::InvalidPresetFile(ares_core::PresetFileFailure::PresetOption(
            failure,
        )) = error
        else {
            return;
        };
        if failure.is_refusal() || failure.file.is_empty() {
            return;
        }
        self.preset_generic_error(&failure.file, &failure.log_reason());
    }

    pub(crate) fn embedded_settings_type_errors(&mut self, errors: &[String]) {
        for error in errors {
            let path = super::backup_path::settings_backup_path();
            self.loading_error(format_args!(
                "load_from_json: parse {} error, {error}",
                path.display()
            ));
        }
    }

    pub(crate) fn preset_invalid_json_type(&mut self, file: &str, key: &str) {
        // Config.cpp:1170-1175 logs the skipped non-string/non-array value.
        self.preset_file_error(format_args!(
            "load_from_json: parse {file} error, invalid json type for {key}"
        ));
    }

    pub(crate) fn preset_invalid_json_array(&mut self, file: &str, key: &str) {
        // Config.cpp:1049-1052 logs the invalid array before breaking out of the key loop.
        self.preset_file_error(format_args!(
            "load_from_json: parse {file} error, invalid json array for {key}"
        ));
    }

    pub(crate) fn malformed_setting_file(&mut self, file: &str, reason: &str) {
        // Config.cpp:1162 logs the parse error, then OrcaSlicer.cpp:2218 the failed load.
        self.preset_file_error(format_args!(
            "load_from_json: parse {file} got a nlohmann::detail::parse_error, reason = {reason}"
        ));
        self.preset_file_error(format_args!(
            "operator():Can not load config from file {file}"
        ));
    }

    pub(crate) fn preset_generic_error(&mut self, file: &str, reason: &str) {
        // Config.cpp:1145-1165 logs the generic parse exception, then
        // OrcaSlicer.cpp:2218 streams the failed load through the log.
        self.error(format_args!(
            "load_from_json: parse {file} got a generic exception, reason = {reason}"
        ));
        self.error(format_args!(
            "operator():Can not load config from file {file}"
        ));
    }

    pub(crate) fn filament_printer_technology(&mut self, technology: u8, file: &str) {
        // OrcaSlicer.cpp:2441 streams the `unsigned char` enum as a raw byte.
        self.preset_file_error(format_args!(
            "invalid printer_technology {}, from filament file {file}",
            technology as char
        ));
    }

    pub(crate) fn unknown_config_type_in_filaments(&mut self, kind: &str, file: &str) {
        // OrcaSlicer.cpp:2431 logs before CLI_CONFIG_FILE_ERROR.
        self.preset_file_error(format_args!(
            "run: unknown config type {kind} of file {file} in load-filaments"
        ));
    }

    pub(crate) fn convex_hull_failed(&mut self) {
        // TriangleMesh.cpp:1382 logs when `its_convex_hull` cannot build a 3D hull.
        self.loading_error(format_args!(
            "its_convex_hull: Unable to create convex hull"
        ));
    }

    pub(crate) fn cannot_open_file(&mut self, path: &std::path::Path) {
        // bbs_3mf.cpp:1843 logs without a space before the resolved path.
        let path = crate::positional_warnings::resolve_input(path);
        self.loading_error(format_args!("Unable to open the file{}", path.display()));
    }
}

/// Writes tree-support warnings to stdout in native emission order.
pub(crate) fn tree_support_diagnostic(event: ares_core::TreeSupportDiagnostic) {
    use ares_core::TreeSupportDiagnostic::{
        NotPrecalculatedAvoidance, NotPrecalculatedCollision, NotPrecalculatedHolefreeCollision,
        NotPrecalculatedPlaceableAreas, NotPrecalculatedWallRestriction, PotentiallyLostBranch,
    };
    match event {
        NotPrecalculatedPlaceableAreas { radius, layer } => println!(
            "Error: Not precalculated Placeable areas requested, radius {radius}, layer {layer}, critical: 0"
        ),
        NotPrecalculatedCollision => {
            println!("Error: Not precalculated Collision requested., critical: 0")
        }
        NotPrecalculatedHolefreeCollision => {
            println!("Error: Not precalculated Holefree Collision requested., critical: 0")
        }
        NotPrecalculatedAvoidance { to_model: true } => {
            println!("Error: Not precalculated Avoidance(to model) requested., critical: 0")
        }
        NotPrecalculatedAvoidance { to_model: false } => {
            println!("Error: Not precalculated Avoidance(to buildplate) requested., critical: 0")
        }
        NotPrecalculatedWallRestriction { minimum_xy: true } => println!(
            "Error: Not precalculated Wall restriction of minimum xy distance requested )., critical: 0"
        ),
        NotPrecalculatedWallRestriction { minimum_xy: false } => {
            println!("Error: Not precalculated Wall restriction requested )., critical: 0")
        }
        PotentiallyLostBranch => println!("Error: Potentially lost branch!, critical: 1"),
    }
}
