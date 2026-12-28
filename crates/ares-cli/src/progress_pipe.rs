#[cfg(target_os = "linux")]
use std::{
    cell::RefCell,
    fs::{File, OpenOptions},
    io::Write,
    os::unix::fs::{FileTypeExt, OpenOptionsExt},
    path::Path,
    thread,
    time::Duration,
};

use ares_core::{CliPresetProject, SlicerContext, SlicingStatus};
#[cfg(target_os = "linux")]
use serde::Serialize;

use crate::args::DirectSliceArgs;

#[cfg(target_os = "linux")]
#[derive(Default)]
pub(super) struct ProgressPipe {
    state: RefCell<State>,
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct State {
    writer: Option<File>,
    plate_count: i32,
    plate_index: i32,
    plate_percent: i32,
    total_percent: i32,
    pending_saved_plate: Option<SavedPlateStart>,
}

#[cfg(target_os = "linux")]
struct SavedPlateStart {
    index: u32,
    count: usize,
    advisory: String,
}

#[cfg(target_os = "linux")]
enum RecordText<'a> {
    Message(&'a str),
    Warning(&'a str),
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
impl ProgressPipe {
    pub(super) fn start_project(args: &DirectSliceArgs) -> Self {
        Self::open(pipe_path(args))
    }

    fn open(path: Option<&Path>) -> Self {
        let progress = Self {
            state: RefCell::new(State {
                writer: path.and_then(open_fifo),
                ..State::default()
            }),
        };
        // OrcaSlicer.cpp:1628–1637 starts the manager before loading.
        progress.update(1, "Start to load files");
        progress
    }

    pub(super) fn select_saved_plate(&self, index: u32, count: usize) {
        let mut state = self.state.borrow_mut();
        if state.writer.is_some() {
            state.pending_saved_plate = Some(SavedPlateStart {
                index,
                count,
                advisory: String::new(),
            });
        }
    }

    pub(super) fn collect_selected_advisory(&self, warning: &str) {
        if let Some(start) = self.state.borrow_mut().pending_saved_plate.as_mut() {
            if !start.advisory.is_empty() {
                start.advisory.push('\n');
            }
            start.advisory.push_str(warning);
        }
    }

    pub(super) fn loading_finished(&self) {
        // OrcaSlicer.cpp:4903–4905 reports that input loading is complete.
        self.update(2, "Loading files finished");
    }

    pub(super) fn prepare_slice(&self) -> Option<impl FnMut(&SlicingStatus<'_>)> {
        self.state.borrow().writer.as_ref()?;
        self.update(3, "Prepare slicing");
        Some(move |status: &SlicingStatus<'_>| {
            let pending = self.state.borrow_mut().pending_saved_plate.take();
            if let Some(start) = pending {
                self.plate_started(start.index, start.count, &start.advisory);
            }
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
        self.select_saved_plate(1, 1);
        self.prepare_slice()
    }

    pub(super) fn begin_selected_project<'a>(
        &'a self,
        project: &CliPresetProject,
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
        let callback = self.prepare_slice()?;
        self.select_saved_plate(index, 1);
        Some(callback)
    }

    fn plate_started(&self, index: u32, count: usize, advisory: &str) {
        // OrcaSlicer.cpp:7061–7077 uses the validation text instead of "Slicing begins".
        self.set_plate_info(index as i32, count as i32);
        if advisory.is_empty() {
            self.update(4, "Slicing begins");
        } else {
            self.state.borrow_mut().write(RecordText::Warning(advisory));
        }
    }

    pub(super) fn plate_finished(&self) {
        self.update(100, "Slicing finished");
    }

    pub(super) fn finish_project(&self) {
        // OrcaSlicer.cpp:7295–7299,8112–8119 returns to plate zero and stops the writer.
        let count = self.state.borrow().plate_count;
        self.set_plate_info(0, count);
        self.update(100, "All done, Success");
        self.state.borrow_mut().writer = None;
    }

    pub(super) fn export_milestones(&self) {
        // OrcaSlicer.cpp:7375–7377,8056–8058 reports export progress at plate zero.
        let count = self.state.borrow().plate_count;
        self.set_plate_info(0, count);
        self.update(94, "Generate thumbnails");
        self.update(97, "Exporting 3mf");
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

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
pub(super) fn with_callback<'a>(
    mut context: SlicerContext<'a>,
    callback: &'a mut Option<impl FnMut(&SlicingStatus<'_>)>,
) -> SlicerContext<'a> {
    if let Some(callback) = callback {
        context.set_status_callback_with_warnings(callback);
    }
    context
}

#[cfg(target_os = "linux")]
fn pipe_path(args: &DirectSliceArgs) -> Option<&Path> {
    args.pipe
        .as_deref()
        .filter(|path| !path.as_os_str().is_empty())
}

#[cfg(target_os = "linux")]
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

#[cfg(not(target_os = "linux"))]
#[derive(Default)]
pub(super) struct ProgressPipe {
    _private: (),
}

#[cfg(not(target_os = "linux"))]
impl ProgressPipe {
    pub(super) fn start_project(_args: &DirectSliceArgs) -> Self {
        Self { _private: () }
    }

    pub(super) fn select_saved_plate(&self, _index: u32, _count: usize) {}

    pub(super) fn collect_selected_advisory(&self, _warning: &str) {}

    pub(super) fn loading_finished(&self) {}

    pub(super) fn prepare_slice(&self) -> Option<impl FnMut(&SlicingStatus<'_>)> {
        None::<fn(&SlicingStatus<'_>)>
    }

    pub(super) fn begin_slice(&self) -> Option<impl FnMut(&SlicingStatus<'_>)> {
        None::<fn(&SlicingStatus<'_>)>
    }

    pub(super) fn begin_selected_project<'a>(
        &'a self,
        _project: &CliPresetProject,
        _index: u32,
    ) -> Option<impl FnMut(&SlicingStatus<'_>) + use<'a>> {
        None::<fn(&SlicingStatus<'_>)>
    }

    pub(super) fn plate_finished(&self) {}

    pub(super) fn finish_project(&self) {}

    pub(super) fn export_milestones(&self) {}
}

#[cfg(not(target_os = "linux"))]
pub(super) fn with_callback<'a>(
    context: SlicerContext<'a>,
    _callback: &'a mut Option<impl FnMut(&SlicingStatus<'_>)>,
) -> SlicerContext<'a> {
    context
}
