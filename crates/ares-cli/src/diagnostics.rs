mod vendor;

use std::{
    ffi::OsString,
    fmt, fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(clap::Args)]
pub(crate) struct DiagnosticLog {
    /// Diagnostic verbosity (0: fatal, 1: error, 2: warning, 3: info, 4: debug, 5: trace).
    #[arg(
        long,
        default_value_t = 1,
        allow_hyphen_values = true,
        value_name = "LEVEL"
    )]
    debug: i32,
    /// Write diagnostics to FILE instead of 00000.log in the working directory.
    #[arg(long, allow_hyphen_values = true, value_name = "FILE")]
    logfile: Option<OsString>,
    #[arg(skip)]
    file: Option<fs::File>,
}

impl DiagnosticLog {
    pub(crate) fn silent() -> Self {
        Self {
            debug: 0,
            logfile: None,
            file: None,
        }
    }

    pub(crate) fn standard() -> Self {
        Self {
            debug: 1,
            logfile: None,
            file: None,
        }
    }

    pub(crate) fn debug_level(&self) -> i32 {
        self.debug
    }

    pub(crate) fn startup_version(&mut self) {
        // OrcaSlicer.cpp:1524–1538: a warning after CLI log setup, before input loading.
        self.warning(format_args!(
            "cli mode, Current OrcaSlicer Version {}",
            ares_core::ORCA_SLICER_COMPATIBILITY_VERSION
        ));
    }

    pub(crate) fn bed_reduction(&mut self, [x, y, z]: [i32; 3], [w, d, h]: [i32; 3]) {
        // OrcaSlicer.cpp:4420–4424 logs the reduction and continues loading.
        self.error(format_args!(
            "old printable size {{{x}, {y}, {z}}} is larger than new printable size {{{w}, {d}, {h}}}, the object size should be limited"
        ));
    }

    fn hybrid_nozzle(&mut self) {
        // PrintConfig.cpp:786–790, unsupported physical nozzle variant.
        self.error(format_args!(
            "get_extruder_variant_string, unsupported NozzleVolumeType=2"
        ));
    }

    pub(crate) fn gcode_diagnostic(
        &mut self,
        directory: Option<&Path>,
        event: ares_core::GCodeDiagnostic<'_>,
    ) {
        // Native opens the output before feeding commands to the processor.
        if self.debug != 0 && crate::gcode_file_sink::prepare_parent(directory, Some(self)).is_ok()
        {
            match event {
                ares_core::GCodeDiagnostic::InvalidTool(command) => {
                    self.error(format_args!("Invalid T command ({command})."))
                }
                ares_core::GCodeDiagnostic::HybridNozzle => self.hybrid_nozzle(),
            }
        }
    }

    pub(crate) fn project_slice_error(
        &mut self,
        directory: Option<&Path>,
        plate: u32,
        error: &ares_core::SliceError,
    ) {
        use ares_core::SliceError;
        match error {
            // OrcaSlicer.cpp:7009–7016 logs err.string verbatim, including any trailing LF.
            SliceError::Validate { message, .. }
            | SliceError::FilamentsDifferentTemperature { message, .. }
            | SliceError::SequentialPrintCollision { message, .. }
            | SliceError::LayeredPrintCollision { message, .. } => {
                self.error(format_args!("got error when validate: {message}"));
            }
            SliceError::CustomGCode { .. } => {
                // Native has opened the temporary file before checking placeholders
                // (GCode.cpp:2911–2916,2963–2968). Keep the existing export failure on I/O errors.
                let _ = crate::gcode_file_sink::prepare_parent(directory, Some(self));
                self.error(format_args!(
                    "found slicing or export error for partplate {plate}"
                ));
            }
            SliceError::Slicing { .. } | SliceError::FilamentHeadGrouping { .. } => {
                // OrcaSlicer.cpp:7280–7285: caught slicing exceptions log the per-plate
                // failure before ex.what() reaches stderr.
                self.error(format_args!(
                    "found slicing or export error for partplate {plate}"
                ));
            }
            SliceError::WipeTowerOutsidePrintableArea {
                footprint_record, ..
            } => {
                // Print.cpp:5637 records the generated footprint bounds before the thrown error.
                self.error(format_args!("{footprint_record}"));
                self.error(format_args!(
                    "found slicing or export error for partplate {plate}"
                ));
            }
            SliceError::EmptyFirstLayers { .. } => {
                // OrcaSlicer.cpp:7274–7279: SlicingErrors logs the aggregated per-object
                // message after the plate prefix.
                self.error(format_args!(
                    "found slicing or export error for partplate {plate}: {error}"
                ));
            }
            SliceError::NozzleManualAdmission => {
                // OrcaSlicer.cpp:6829–6835 logs the source line when a Nozzle Manual map is missing.
                self.error(format_args!(
                    "6833, can not find filament_volume_map/filament_nozzle_map/filament_map under Nozzle Manual mode"
                ));
            }
            SliceError::ToolpathOutsidePrintableArea { error_code, .. } => {
                let label = if (*error_code & 0b11100) != 0 {
                    "the printers!"
                } else {
                    "multi extruder printers!"
                };
                // GCode.cpp:2904–2908 creates the parent before the result is
                // checked at OrcaSlicer.cpp:7196–7205.
                if crate::gcode_file_sink::prepare_parent(directory, Some(self)).is_ok() {
                    self.error(format_args!(
                        "plate {plate}: found gcode in unprintable area of {label} gcode_result->gcode_check_result.error_code = {error_code}"
                    ));
                }
            }
            SliceError::TriangleCountExceedsLimit { count, limit } => {
                // OrcaSlicer.cpp:6639 writes to the file sink, not to stderr.
                self.error(format_args!(
                    "plate {plate}: triangle count {count} exceeds the limit:{limit}"
                ));
            }
            SliceError::GroundFacePointMiss => {
                // OrcaSlicer.cpp:5119-5128 logs the point miss before returning CLI_INVALID_PARAMS.
                self.error(format_args!(
                    "Invalid params: ground_face_point: no face of any object contains the point"
                ));
            }
            SliceError::NoPrintableObjectsAfterSkip { skipped } => {
                // OrcaSlicer.cpp:6676 logs the per-plate skip failure.
                self.error(format_args!(
                    "plate {plate}: Nothing to be sliced, after skipping {skipped} objects."
                ));
            }
            SliceError::ProcessNotCompatible => self.process_not_compatible(),
            SliceError::FilamentSupportCount {
                support_count,
                palette_count,
            }
            | SliceError::FilamentSupportPaletteMismatch {
                support_count,
                palette_count,
            } => self.filament_support_palette_mismatch(*support_count, *palette_count),
            SliceError::FlowSpacing(_) => {
                self.error(format_args!(
                    "found slicing or export error for partplate {plate}"
                ));
            }
            _ => self.volume_error(plate, error),
        }
    }

    pub(crate) fn malformed_setting_file(&mut self, file: &str, reason: &str) {
        // Config.cpp:1162 logs the parse error, then OrcaSlicer.cpp:2218 the failed load.
        self.error(format_args!(
            "load_from_json: parse {file} got a nlohmann::detail::parse_error, reason = {reason}"
        ));
        self.error(format_args!(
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
        self.error(format_args!(
            "invalid printer_technology {}, from filament file {file}",
            technology as char
        ));
    }

    pub(crate) fn process_not_compatible(&mut self) {
        // OrcaSlicer.cpp:3001 logs before recording CLI_PROCESS_NOT_COMPATIBLE.
        self.error(format_args!(
            "run 3001: process not compatible with printer."
        ));
    }

    pub(crate) fn filament_support_palette_mismatch(
        &mut self,
        support_count: usize,
        palette_count: usize,
    ) {
        // OrcaSlicer.cpp:3931 logs before CLI_CONFIG_FILE_ERROR.
        self.error(format_args!(
            "filament_is_support's count {support_count} not equal to filament_colour's size {palette_count}"
        ));
    }

    pub(crate) fn unknown_config_type_in_filaments(&mut self, kind: &str, file: &str) {
        // OrcaSlicer.cpp:2431 logs before CLI_CONFIG_FILE_ERROR.
        self.error(format_args!(
            "run: unknown config type {kind} of file {file} in load-filaments"
        ));
    }

    pub(crate) fn obj_load_error(&mut self, path: &Path, error: &ares_core::SliceError) {
        use ares_core::SliceError;
        // OBJ.cpp:46-47,93,98,141,227; OrcaSlicer.cpp:8216-8217 resolves positional inputs.
        let path = crate::positional_warnings::resolve_input(path);
        let path = path.display();
        let message = match error {
            SliceError::ModelRead(inner) => match inner.as_ref() {
                SliceError::InvalidInput(message) => Some(message.as_str()),
                _ => None,
            },
            SliceError::InvalidInput(message) => Some(message.as_str()),
            _ => None,
        };
        match message {
            Some(message) if message == "This OBJ file couldn't be read because it's empty." => {
                self.error(format_args!("load_obj: {message} {path}"));
            }
            Some(message)
                if matches!(
                    message,
                    "The file contains polygons with more than 4 vertices."
                        | "The file contains polygons with less than 2 vertices."
                        | "The file contains invalid vertex index."
                ) =>
            {
                self.error(format_args!("load_obj: failed to parse {path}. {message}"));
            }
            _ => self.error(format_args!("load_obj: failed to parse {path}")),
        }
    }

    pub(crate) fn amf_load_error(&mut self, error: &ares_core::AmfLoadError) {
        // Format/AMF.cpp:927 logs the parser line and message before load failure.
        if let Some(message) = error.diagnostic() {
            self.error(format_args!("{message}"));
        }
    }

    pub(crate) fn invalid_plate_selection(&mut self, selection: i32, total: usize) {
        // OrcaSlicer.cpp:5293
        self.error(format_args!("invalid plate id {selection}, total {total}"));
    }

    pub(crate) fn repetitions_invalid_plate(&mut self, selection: i32, total: usize) {
        // OrcaSlicer.cpp:4952
        self.error(format_args!(
            "Invalid params:invalid plate {selection} to slice, total {total}"
        ));
    }

    pub(crate) fn warning(&mut self, message: fmt::Arguments<'_>) {
        if self.debug >= 2 {
            self.record(message);
        }
    }

    pub(crate) fn error(&mut self, message: fmt::Arguments<'_>) {
        // utils.cpp:160–200: level zero accepts fatal messages, but not errors.
        if self.debug != 0 {
            self.record(message);
        }
    }

    pub(crate) fn embedded_settings_parse_error(&mut self, reason: &str) {
        let path = settings_backup_path();
        self.error(format_args!(
            "load_from_json: parse {} got a nlohmann::detail::parse_error, reason = {reason}",
            path.display()
        ));
        self.error(format_args!(
            "Error load config from json:JsonParseError: {reason}"
        ));
    }

    // OrcaSlicer.cpp:6563,6617. The same code can also refer to an empty
    // import or an empty print after apply, which have different diagnostics.
    pub(crate) fn volume_error(&mut self, plate: u32, error: &ares_core::SliceError) {
        use ares_core::SliceError;
        match error {
            SliceError::PartlyOutside(name) => self.error(format_args!(
                "plate {plate}: Found Object {name} partly inside, can not be sliced."
            )),
            SliceError::EmptyVolumeBeforeApply | SliceError::EmptyVolumeAfterUnrotatedArrange { .. } => self.error(format_args!(
                "plate {plate}: Nothing to be sliced, Either the print is empty or no object is fully inside the print volume before apply."
            )),
            _ => {}
        }
    }

    fn record(&mut self, message: fmt::Arguments<'_>) {
        if self.file.is_none() {
            self.file = self.open_file();
        }
        if let Some(file) = &mut self.file {
            let _ = writeln!(file, "{message}");
        }
    }

    fn open_file(&self) -> Option<fs::File> {
        let path = self
            .logfile
            .as_deref()
            .filter(|path| !path.is_empty())
            .map(Path::new)
            .unwrap_or_else(|| Path::new("00000.log"));
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent).ok()?;
        }
        fs::File::create(path).ok()
    }
}

fn settings_backup_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    #[cfg(target_os = "linux")]
    let uid = unsafe { libc::getuid() };
    #[cfg(not(target_os = "linux"))]
    let uid = 0;
    path.push(format!("orcaslicer_{uid}"));
    path.push("orcaslicer_model");
    #[cfg(target_os = "linux")]
    let (day, month, mday, hour, minute, second) = {
        const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let now = unsafe { libc::time(std::ptr::null_mut()) };
        let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
        let ok = unsafe { !libc::localtime_r(&now, &mut tm).is_null() };
        if ok {
            (
                DAYS.get(tm.tm_wday as usize).copied().unwrap_or("Sun"),
                MONTHS.get(tm.tm_mon as usize).copied().unwrap_or("Jan"),
                tm.tm_mday,
                tm.tm_hour,
                tm.tm_min,
                tm.tm_sec,
            )
        } else {
            ("Sun", "Jan", 1, 0, 0, 0)
        }
    };
    #[cfg(not(target_os = "linux"))]
    let (day, month, mday, hour, minute, second) = ("Sun", "Jan", 1, 0, 0, 0);
    path.push(format!("{day}_{month}_{mday:02}"));
    path.push(format!(
        "{hour:02}_{minute:02}_{second:02}#{}#3",
        std::process::id()
    ));
    path.push("_temp_3.config");
    path
}

/// Writes tree-support warnings to stdout in native emission order.
pub(crate) fn tree_support_diagnostic(event: ares_core::TreeSupportDiagnostic) {
    match event {
        ares_core::TreeSupportDiagnostic::NotPrecalculatedPlaceableAreas { radius, layer } => {
            println!(
                "Error: Not precalculated Placeable areas requested, radius {radius}, layer {layer}, critical: 0"
            );
        }
    }
}
