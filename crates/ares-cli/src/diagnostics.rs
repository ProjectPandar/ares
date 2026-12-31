mod backup_path;
mod export_parent;
mod preset;
mod refresh;
mod reports;
mod saved;
mod startup;
mod vendor;

use reports::LoadingReports;

use std::{cell::RefCell, ffi::OsString, fmt, fs, io::Write, path::Path};

use ares_core::{CliPresetProject, SliceError, SlicerContext};

use backup_path::settings_backup_path;
pub(crate) use preset::tree_support_diagnostic;

#[derive(clap::Args)]
pub(crate) struct DiagnosticLog {
    /// Diagnostic verbosity (0: fatal, 1: error, 2: warning, 3: info, 4: debug, 5: trace).
    #[arg(
        long,
        default_value_t = 1,
        value_name = "LEVEL",
        value_parser = crate::args::parse_cli_int
    )]
    debug: i32,
    /// Write diagnostics to FILE instead of 00000.log in the working directory.
    #[arg(long, value_name = "FILE")]
    logfile: Option<OsString>,
    #[arg(skip)]
    file: RefCell<Option<fs::File>>,
    #[arg(skip)]
    bed_reduction_logged: bool,
    #[arg(skip)]
    saved_load_bed_reduced: bool,
    #[arg(skip)]
    load_slicedata_shrink_logged: bool,
    #[arg(skip)]
    embedded_settings_parse_error_logged: bool,
    #[arg(skip)]
    startup_version_logged: bool,
    #[arg(skip)]
    loading_reports: LoadingReports,
}

/// Records G-code processor diagnostics until the route's log is available.
pub(crate) struct GcodeRecorder {
    directory: Option<std::path::PathBuf>,
    events: std::cell::RefCell<Vec<RecordedGCode>>,
}

enum RecordedGCode {
    InvalidTool(String),
    HybridNozzle,
}

impl GcodeRecorder {
    pub(crate) fn new(directory: Option<std::path::PathBuf>) -> Self {
        Self {
            directory,
            events: Default::default(),
        }
    }

    pub(crate) fn callback(&self) -> impl Fn(ares_core::GCodeDiagnostic<'_>) + '_ {
        move |event| {
            let event = match event {
                ares_core::GCodeDiagnostic::InvalidTool(command) => {
                    RecordedGCode::InvalidTool(command.to_owned())
                }
                ares_core::GCodeDiagnostic::HybridNozzle => RecordedGCode::HybridNozzle,
            };
            self.events.borrow_mut().push(event);
        }
    }

    pub(crate) fn flush(&self, log: &mut DiagnosticLog) {
        for event in self.events.borrow_mut().drain(..) {
            match event {
                RecordedGCode::InvalidTool(command) => log.gcode_diagnostic(
                    self.directory.as_deref(),
                    ares_core::GCodeDiagnostic::InvalidTool(&command),
                ),
                RecordedGCode::HybridNozzle => log.gcode_diagnostic(
                    self.directory.as_deref(),
                    ares_core::GCodeDiagnostic::HybridNozzle,
                ),
            }
        }
    }
}

impl DiagnosticLog {
    pub(crate) fn silent() -> Self {
        Self {
            debug: 0,
            logfile: None,
            file: RefCell::new(None),
            bed_reduction_logged: false,
            saved_load_bed_reduced: false,
            load_slicedata_shrink_logged: false,
            embedded_settings_parse_error_logged: false,
            startup_version_logged: false,
            loading_reports: LoadingReports::Nothing,
        }
    }

    pub(crate) fn standard() -> Self {
        Self {
            debug: 1,
            ..Self::silent()
        }
    }

    pub(crate) fn slicedata_load_fallback(&mut self, event: ares_core::SliceDataFallback) {
        match event {
            ares_core::SliceDataFallback::PlateError { plate, ret } => {
                // OrcaSlicer.cpp:7095-7098
                self.warning(format_args!(
                    "plate {plate}: load Slicing data error, ret={ret}"
                ));
                self.warning(format_args!("plate {plate}: switch normal slicing"));
            }
            ares_core::SliceDataFallback::MissingSharedObject { loaded_id } => {
                // Print.cpp:3405
                self.warning(format_args!(
                    "Also can not find the shared object, identify_id {loaded_id}, maybe shared object is skipped"
                ));
            }
        }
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
        self.preset_option_failure(error);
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
            SliceError::Slicing { .. } => {
                self.error(format_args!(
                    "found slicing or export error for partplate {plate}"
                ));
            }
            SliceError::FilamentHeadGrouping { .. } => {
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
                    "6897, can not find filament_volume_map/filament_nozzle_map/filament_map under Nozzle Manual mode"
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
            SliceError::InvalidScaleRatio(_) => {
                self.error(format_args!("Invalid params:{error}"));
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
            SliceError::NewMachineNotSupported {
                printer_name,
                system_name,
            } => self.new_machine_not_supported(printer_name, system_name),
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
            SliceError::FilamentCanNotMap {
                plate_index,
                auto_mode,
            } => {
                // OrcaSlicer.cpp:6763,6885 logs the mapping mode before CLI_FILAMENT_CAN_NOT_MAP.
                let mode = if *auto_mode { "auto" } else { "manual" };
                self.error(format_args!(
                    "plate {plate_index} : some filaments can not be mapped under {mode} mode for multi extruder printer "
                ));
            }
            _ => self.volume_error(plate, error),
        }
    }

    pub(crate) fn new_machine_not_supported(&mut self, printer_name: &str, system_name: &str) {
        // OrcaSlicer.cpp:3026 logs before recording CLI_3MF_NEW_MACHINE_NOT_SUPPORTED.
        self.error(format_args!(
            "run 3026 : current 3mf file not support the new printer {printer_name}, new_printer_system_name {system_name}"
        ));
    }

    pub(crate) fn process_not_compatible(&mut self) {
        // OrcaSlicer.cpp:3039 logs before recording CLI_PROCESS_NOT_COMPATIBLE.
        self.error(format_args!(
            "run 3039: process not compatible with printer."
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

    pub(crate) fn error_ref(&self, message: fmt::Arguments<'_>) {
        if self.debug != 0 {
            self.record(message);
        }
    }

    pub(crate) fn post_process_rejected(&mut self, count: usize) {
        // OrcaSlicer.cpp:1849-1851
        self.error(format_args!(
            "normative_check: postprocess not supported, array size {count}"
        ));
    }

    pub(crate) fn embedded_settings_parse_error(&mut self, reason: &str) {
        if self.embedded_settings_parse_error_logged {
            return;
        }
        self.embedded_settings_parse_error_logged = true;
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
            SliceError::ColoredObjMissingFilaments
            | SliceError::ColoredObjFilamentColourOverride => self.error(format_args!("{error}")),
            SliceError::PartlyOutside(name) => self.error(format_args!(
                "plate {plate}: Found Object {name} partly inside, can not be sliced."
            )),
            SliceError::EmptyVolumeBeforeApply | SliceError::EmptyVolumeAfterUnrotatedArrange { .. } => self.error(format_args!(
                "plate {plate}: Nothing to be sliced, Either the print is empty or no object is fully inside the print volume before apply."
            )),
            SliceError::NoSuitableObjects(reason) if reason == SliceError::EMPTY_PLATE_REASON => self.error(format_args!(
                "plate {plate}: Nothing to be sliced, Either the print is empty or no object is fully inside the print volume after apply."
            )),
            _ => {}
        }
    }

    fn record(&self, message: fmt::Arguments<'_>) {
        let mut file = self.file.borrow_mut();
        if file.is_none() {
            *file = self.open_file();
        }
        if let Some(file) = file.as_mut() {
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

/// The refusal of embedded post-processing scripts, with its log line (OrcaSlicer.cpp:1849-1853).
pub(crate) fn check_post_process(
    project: &CliPresetProject,
    context: &SlicerContext<'_>,
    log: Option<&mut DiagnosticLog>,
) -> Result<(), SliceError> {
    let checked = project.check_post_process(context);
    if matches!(checked, Err(SliceError::PostProcessNotSupported))
        && let Some(log) = log
    {
        log.post_process_rejected(project.post_process_count());
    }
    checked
}
