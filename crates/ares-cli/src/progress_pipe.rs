use std::{
    cell::RefCell,
    fs::{File, OpenOptions},
    io::{self, Write},
    os::unix::fs::{FileTypeExt, OpenOptionsExt},
    path::Path,
    thread,
    time::Duration,
};

use ares_core::{
    CliPresetProject, SlicedPlate, SlicerContext, SlicingNotificationType, SlicingStatus,
};
use serde::Serialize;

use crate::{args::DirectSliceArgs, failure::CliFailure};

#[derive(Default)]
pub(super) struct ProgressPipe {
    requested: bool,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    writer: Option<File>,
    plate_count: i32,
    plate_index: i32,
    plate_percent: i32,
    total_percent: i32,
    validation_warning: bool,
    selected_validation_text: String,
}

enum RecordText<'a> {
    Message(&'a str),
    Warning(&'a str),
}

#[derive(Serialize)]
struct Record<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<&'a str>,
    plate_count: i32,
    plate_index: i32,
    plate_percent: i32,
    total_percent: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    warning: Option<&'a str>,
}

impl ProgressPipe {
    pub(super) fn start_direct(args: &DirectSliceArgs) -> Result<Self, CliFailure> {
        let Some(path) = pipe_path(args) else {
            return Ok(Self::default());
        };
        if matches!(args.inputs.as_slice(), [input] if input.extension().is_some_and(|ext| ext == "3mf"))
        {
            return Ok(Self::default());
        }
        if args.selection != Some(1)
            || args.load_settings.is_none()
            || args.load_filaments.is_none()
            || !matches!(args.inputs.as_slice(), [input]
                if crate::input_extension(input).as_deref() == Some("stl"))
        {
            return Err(unsupported(
                "--pipe requires a saved 3MF or --slice 1 with one STL and loaded settings and filaments",
            ));
        }
        Ok(Self::open(Some(path)))
    }

    pub(super) fn start_project(args: &DirectSliceArgs) -> Self {
        Self::open(pipe_path(args))
    }

    fn open(path: Option<&Path>) -> Self {
        let progress = Self {
            requested: path.is_some(),
            state: RefCell::new(State {
                writer: path.and_then(open_fifo),
                ..State::default()
            }),
        };
        // OrcaSlicer.cpp:1628–1637 starts the manager before loading.
        progress.update(1, "Start to load files");
        progress
    }

    pub(super) fn require_saved_project(
        &self,
        project: &CliPresetProject<'_>,
    ) -> Result<(), CliFailure> {
        if self.requested && !project.is_bbl_family_3mf() {
            return Err(unsupported(
                "--pipe requires a saved Orca/BBL 3MF project for 3MF input",
            ));
        }
        Ok(())
    }

    pub(super) fn note_validation_warning(&self) {
        self.state.borrow_mut().validation_warning = true;
    }

    pub(super) fn collect_selected_advisory(&self, warning: &str) {
        let mut state = self.state.borrow_mut();
        if state.writer.is_some() {
            let text = &mut state.selected_validation_text;
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(warning);
        }
    }

    pub(super) fn check_warnings(&self, report: &SlicedPlate) -> Result<(), CliFailure> {
        if self.requested
            && (self.state.borrow().validation_warning
                || report
                    .warnings
                    .iter()
                    .any(|warning| warning.message_type != SlicingNotificationType::NeedSupportOn))
        {
            return Err(unsupported(
                "--pipe warning records are not supported for saved projects",
            ));
        }
        Ok(())
    }

    pub(super) fn loading_finished(&self) {
        // OrcaSlicer.cpp:4903–4905 reports that input loading is complete.
        self.update(2, "Loading files finished");
    }

    pub(super) fn prepare_slice(&self) -> Option<impl FnMut(&SlicingStatus<'_>)> {
        self.state.borrow().writer.as_ref()?;
        self.update(3, "Prepare slicing");
        Some(move |status: &SlicingStatus<'_>| {
            if status.flags
                & (SlicingStatus::UPDATE_PRINT_STEP_WARNINGS
                    | SlicingStatus::UPDATE_PRINT_OBJECT_STEP_WARNINGS)
                != 0
            {
                // OrcaSlicer.cpp:378–399 publishes warnings at the current percentages.
                self.state
                    .borrow_mut()
                    .write(RecordText::Warning(status.text));
            } else {
                self.update(status.percent, status.text);
            }
        })
    }

    pub(super) fn begin_slice(&self) -> Option<impl FnMut(&SlicingStatus<'_>)> {
        self.begin_plate(1)
    }

    pub(super) fn begin_selected_project<'a>(
        &'a self,
        project: &CliPresetProject<'_>,
        index: u32,
    ) -> Option<impl FnMut(&SlicingStatus<'_>) + use<'a>> {
        // OrcaSlicer.cpp:5291–5295 rejects the selection before preparing to slice.
        let plates = project.project()?.plates();
        let selected = if plates.is_empty() {
            index == 1
        } else {
            plates.iter().any(|plate| plate.id() == index)
        };
        if !selected {
            return None;
        }
        let mut callback = self.prepare_slice()?;
        let mut pending_plate = Some(index);
        Some(move |status: &SlicingStatus<'_>| {
            if let Some(index) = pending_plate.take() {
                self.start_selected_plate(index);
            }
            callback(status);
        })
    }

    fn start_selected_plate(&self, index: u32) {
        // OrcaSlicer.cpp:7061–7077 uses the validation text instead of "Slicing begins".
        let text = std::mem::take(&mut self.state.borrow_mut().selected_validation_text);
        if text.is_empty() {
            self.plate_started(index, 1);
        } else {
            self.set_plate_info(index as i32, 1);
            self.state.borrow_mut().write(RecordText::Warning(&text));
        }
    }

    fn begin_plate(&self, index: u32) -> Option<impl FnMut(&SlicingStatus<'_>)> {
        let callback = self.prepare_slice()?;
        self.plate_started(index, 1);
        Some(callback)
    }

    pub(super) fn plate_started(&self, index: u32, count: usize) {
        // OrcaSlicer.cpp:7058–7077 sets the plate before calling Print::process.
        self.set_plate_info(index as i32, count as i32);
        self.update(4, "Slicing begins");
    }

    pub(super) fn plate_finished(&self) {
        self.update(100, "Slicing finished");
    }

    pub(super) fn finish(&self) {
        self.plate_finished();
        self.finish_project();
    }

    pub(super) fn finish_project(&self) {
        // OrcaSlicer.cpp:7295–7299,8112–8119 returns to plate zero and stops the writer.
        let count = self.state.borrow().plate_count;
        self.set_plate_info(0, count);
        self.update(100, "All done, Success");
        self.state.borrow_mut().writer = None;
    }

    fn set_plate_info(&self, index: i32, count: i32) {
        let mut state = self.state.borrow_mut();
        state.plate_index = index;
        state.plate_count = count;
        state.plate_percent = 0;
    }

    fn update(&self, percent: i32, message: &str) {
        let mut state = self.state.borrow_mut();
        // OrcaSlicer.cpp:369–403 suppresses non-increasing progress for the current plate.
        if state.writer.is_none() || percent <= state.plate_percent {
            return;
        }
        state.plate_percent = percent;
        let total = match (state.plate_index, state.plate_count) {
            (0, _) => percent,
            (_, 1) => (3.0 + 0.9 * f64::from(percent)) as i32,
            (index, count) => {
                let offset = 3.0_f32 + ((index - 1) as f32 * 90.0) / count as f32;
                (f64::from(offset) + 0.9 * f64::from(percent) / f64::from(count)) as i32
            }
        };
        state.total_percent = state.total_percent.max(total);
        state.write(RecordText::Message(message));
    }
}

impl State {
    fn write(&mut self, text: RecordText<'_>) {
        let Some(writer) = self.writer.as_mut() else {
            return;
        };
        let (message, warning) = match text {
            RecordText::Message(text) => (Some(text), None),
            RecordText::Warning(text) => (None, Some(text)),
        };
        let mut record = serde_json::to_vec(&Record {
            message,
            plate_count: self.plate_count,
            plate_index: self.plate_index,
            plate_percent: self.plate_percent,
            total_percent: self.total_percent,
            warning,
        })
        .expect("progress record consists of a string and integers");
        record.push(b'\n');
        if writer.write_all(&record).is_err() {
            self.writer = None;
        }
    }
}

pub(super) fn with_callback<'a>(
    mut context: SlicerContext<'a>,
    callback: &'a mut Option<impl FnMut(&SlicingStatus<'_>)>,
) -> SlicerContext<'a> {
    if let Some(callback) = callback {
        context.set_status_callback_with_warnings(callback);
    }
    context
}

fn pipe_path(args: &DirectSliceArgs) -> Option<&Path> {
    args.pipe
        .as_deref()
        .filter(|path| !path.as_os_str().is_empty())
}

fn unsupported(message: &'static str) -> CliFailure {
    io::Error::new(io::ErrorKind::InvalidInput, message).into()
}

fn open_fifo(path: &Path) -> Option<File> {
    if !path.metadata().ok()?.file_type().is_fifo() {
        return None;
    }
    // OrcaSlicer.cpp:406–421 polls for a reader at 20 ms intervals.
    for attempt in 0..50 {
        match OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path)
        {
            Ok(writer) => {
                return writer
                    .metadata()
                    .ok()?
                    .file_type()
                    .is_fifo()
                    .then_some(writer);
            }
            Err(error) if error.raw_os_error() == Some(libc::ENXIO) && attempt < 49 => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => return None,
        }
    }
    None
}
