//! Lazy atomic `BufWriter<File>` implementation of `ares_core::GCodeSink`
//! (`GCode.cpp:2911-2965`).

use std::cell::RefCell;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use ares_core::{GCODE_OUTPUT_BLOCK_SIZE, GCodeSink, SliceError};

static NEXT_TMP_ID: AtomicU64 = AtomicU64::new(0);

enum SinkState {
    Unopened,
    Direct(BufWriter<File>),
    Staged {
        writer: BufWriter<File>,
        tmp_path: PathBuf,
    },
    Failed,
}

type PlateOpener<'a> = dyn Fn(&mut PathBuf) -> io::Result<(File, PathBuf)> + 'a;

/// Streams finalized G-code chunks into a 64 KiB `BufWriter<File>`.
///
/// The destination file is opened lazily on the first non-empty chunk, so
/// validation, slicing, conflict, template, or printable-area errors never
/// create or overwrite the target path. Regular-file destinations stage to a
/// sibling `.tmp` file (`GCode.cpp:2911-2965`) and atomically rename on
/// [`Self::commit`]; dropping without committing removes the staged file.
pub(crate) struct AtomicFileSink<'a> {
    target: PathBuf,
    prepare_parent: Option<&'a dyn Fn() -> io::Result<()>>,
    open_plate: Option<&'a PlateOpener<'a>>,
    state: SinkState,
    error_slot: Option<Rc<RefCell<Option<io::Error>>>>,
    last_error: Option<io::Error>,
}

// GCode.cpp:2904–2908 checks the parent at export, after project diagnostics.
pub(crate) fn prepare_parent(
    directory: Option<&Path>,
    diagnostics: Option<&mut crate::diagnostics::DiagnosticLog>,
) -> io::Result<()> {
    if let Some(parent) = directory
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        fs::create_dir(parent)?;
        if let Some(log) = diagnostics {
            log.error(format_args!(
                "[WARNING]: the parent path {} is not there, create it!",
                parent.display()
            ));
        }
    }
    Ok(())
}

impl<'a> AtomicFileSink<'a> {
    pub(crate) fn new(target: PathBuf) -> Self {
        Self {
            target,
            prepare_parent: None,
            open_plate: None,
            state: SinkState::Unopened,
            error_slot: None,
            last_error: None,
        }
    }

    pub(crate) fn new_with_parent(
        target: PathBuf,
        error_slot: Option<Rc<RefCell<Option<io::Error>>>>,
        prepare_parent: &'a dyn Fn() -> io::Result<()>,
    ) -> Self {
        let mut sink = Self::new(target);
        sink.prepare_parent = Some(prepare_parent);
        sink.error_slot = error_slot;
        sink
    }

    pub(crate) fn for_plate(target: PathBuf, open: &'a PlateOpener<'a>) -> Self {
        let mut sink = Self::new(target);
        sink.open_plate = Some(open);
        sink
    }

    pub(crate) fn take_error(&mut self) -> Option<io::Error> {
        self.last_error.take()
    }

    pub(crate) fn commit(mut self) -> io::Result<()> {
        if self.open_plate.is_some() {
            self.open_if_needed()?;
        }
        match std::mem::replace(&mut self.state, SinkState::Failed) {
            SinkState::Unopened => {
                self.prepare_parent()?;
                File::create(&self.target)?;
                Ok(())
            }
            SinkState::Direct(mut writer) => writer.flush(),
            SinkState::Staged {
                mut writer,
                tmp_path,
            } => {
                let flushed = writer.flush();
                drop(writer);
                if let Err(error) = flushed {
                    let _ = fs::remove_file(&tmp_path);
                    return Err(error);
                }
                if let Err(error) = fs::rename(&tmp_path, &self.target) {
                    let detail = error.to_string();
                    let reason = detail
                        .split_once(" (os error ")
                        .map_or(detail.as_str(), |(reason, _)| reason);
                    return Err(io::Error::other(format!(
                        "Failed to rename the output G-code file from {} to {}.\nError: {reason}\nIs {} locked?\n",
                        tmp_path.display(),
                        self.target.display(),
                        tmp_path.display()
                    )));
                }
                Ok(())
            }
            SinkState::Failed => Err(self
                .last_error
                .take()
                .unwrap_or_else(|| io::Error::other("G-code sink write failed"))),
        }
    }

    fn prepare_parent(&self) -> io::Result<()> {
        self.prepare_parent.map_or(Ok(()), |prepare| prepare())
    }

    fn open_if_needed(&mut self) -> io::Result<()> {
        if !matches!(self.state, SinkState::Unopened) {
            return Ok(());
        }
        if let Some(open) = self.open_plate {
            let (file, tmp_path) = open(&mut self.target)?;
            self.state = SinkState::Staged {
                writer: BufWriter::with_capacity(GCODE_OUTPUT_BLOCK_SIZE, file),
                tmp_path,
            };
            return Ok(());
        }
        self.prepare_parent()?;
        let direct = match fs::symlink_metadata(&self.target) {
            Ok(meta) => !meta.is_file(),
            Err(_) => false,
        };
        if direct {
            let file = File::create(&self.target)?;
            self.state = SinkState::Direct(BufWriter::with_capacity(GCODE_OUTPUT_BLOCK_SIZE, file));
            return Ok(());
        }
        let Some(tmp_path) = staging_path(&self.target) else {
            let file = File::create(&self.target)?;
            self.state = SinkState::Direct(BufWriter::with_capacity(GCODE_OUTPUT_BLOCK_SIZE, file));
            return Ok(());
        };
        let file = File::create(&tmp_path)?;
        self.state = SinkState::Staged {
            writer: BufWriter::with_capacity(GCODE_OUTPUT_BLOCK_SIZE, file),
            tmp_path,
        };
        Ok(())
    }

    fn record_error(&mut self, error: io::Error) -> SliceError {
        let message = format!("failed writing G-code output: {error}");
        self.cleanup();
        if let Some(slot) = &self.error_slot {
            *slot.borrow_mut() = Some(error);
        } else {
            self.last_error = Some(error);
        }
        SliceError::InvalidInput(message)
    }

    fn cleanup(&mut self) {
        if let SinkState::Staged { writer, tmp_path } =
            std::mem::replace(&mut self.state, SinkState::Failed)
        {
            drop(writer);
            let _ = fs::remove_file(tmp_path);
        }
    }
}

impl GCodeSink for AtomicFileSink<'_> {
    fn write_chunk(&mut self, chunk: &[u8]) -> Result<(), SliceError> {
        if chunk.is_empty() {
            return Ok(());
        }
        if let Err(error) = self.open_if_needed() {
            return Err(self.record_error(error));
        }
        let written = match &mut self.state {
            SinkState::Direct(writer) | SinkState::Staged { writer, .. } => writer.write_all(chunk),
            SinkState::Unopened | SinkState::Failed => {
                Err(io::Error::other("G-code sink is closed"))
            }
        };
        if let Err(error) = written {
            return Err(self.record_error(error));
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), SliceError> {
        let flushed = match &mut self.state {
            SinkState::Direct(writer) | SinkState::Staged { writer, .. } => writer.flush(),
            SinkState::Unopened | SinkState::Failed => Ok(()),
        };
        if let Err(error) = flushed {
            return Err(self.record_error(error));
        }
        Ok(())
    }
}

// GCode.cpp:2901–2937 stages plate output at the literal path plus .tmp.
pub(crate) fn open_plate(
    target: &mut PathBuf,
    filename: Option<&Result<String, String>>,
    log: &mut crate::diagnostics::DiagnosticLog,
) -> io::Result<(File, PathBuf)> {
    if let Some(result) = filename {
        let name = result
            .as_ref()
            .map_err(|message| io::Error::other(message.clone()))?;
        if Path::new(name).file_name() != Some(std::ffi::OsStr::new(name)) {
            return Err(io::Error::other("Expected a single G-code filename"));
        }
        target.push(name);
        // PrintBase.cpp:94–100 appends the default extension after rendering.
        if target.extension().is_none() {
            target.set_extension("gcode");
        }
    }
    let path = target.as_path();
    let parent = path.parent().unwrap();
    prepare_parent(Some(parent), Some(log)).map_err(|error| {
        let Some(code) = error.raw_os_error() else {
            return error;
        };
        let detail = error.to_string();
        let reason = detail
            .split_once(" (os error ")
            .map_or(detail.as_str(), |(s, _)| s);
        io::Error::other(format!(
            "boost::filesystem::create_directory: {reason} [system:{code}]: \"{}\"",
            parent.display()
        ))
    })?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp_path = PathBuf::from(tmp);
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(&tmp_path);
    let file = File::create_new(&tmp_path).map_err(|_| {
        let detail = format!(
            "G-code export to {} failed.\nCannot open the file for writing.\n",
            path.display()
        );
        log.error(format_args!("{detail}"));
        io::Error::other(detail)
    })?;
    Ok((file, tmp_path))
}

pub(crate) fn with_output<'a>(
    context: ares_core::SlicerContext<'a>,
    (filename, output): (&'a str, &Path),
    name: &'a std::cell::RefCell<Option<Result<String, String>>>,
) -> ares_core::SlicerContext<'a> {
    if output.is_dir() {
        context.with_gcode_filename(filename, name)
    } else {
        context
    }
}

pub(crate) fn write_gcode(
    filename: Option<&Result<String, String>>,
    path: &Path,
    bytes: &[u8],
    log: &mut crate::diagnostics::DiagnosticLog,
) -> io::Result<()> {
    let log = RefCell::new(log);
    let open = |path: &mut PathBuf| open_plate(path, filename, &mut log.borrow_mut());
    let mut sink = AtomicFileSink::for_plate(path.to_owned(), &open);
    let result = sink.write_chunk(bytes);
    match sink.take_error() {
        Some(error) => Err(error),
        None => match result {
            Ok(()) => sink.commit(),
            Err(error) => Err(io::Error::other(error.to_string())),
        },
    }
}

pub(crate) fn write_loose_gcode(
    filename: Option<&Result<String, String>>,
    path: &Path,
    bytes: &[u8],
    (id, plate): (u32, &ares_core::SlicedPlate),
    log: &mut crate::diagnostics::DiagnosticLog,
) -> Result<(), SliceError> {
    write_gcode(filename, path, bytes, log).map_err(|error| export_error(error, id, plate))
}

pub(crate) fn export_error(
    error: io::Error,
    plate_index: u32,
    plate: &ares_core::SlicedPlate,
) -> SliceError {
    SliceError::Slicing {
        message: error.to_string(),
        plate_index,
        layer_height: plate.layer_height,
        wall_loops: plate.wall_loops,
        sparse_infill_density: plate.sparse_infill_density,
    }
}

impl Drop for AtomicFileSink<'_> {
    fn drop(&mut self) {
        self.cleanup();
    }
}

/// Plate output sink for runs where `--outputdir` is optional.
pub(crate) enum PlateSink<'a> {
    File(AtomicFileSink<'a>),
    Discard,
}

impl PlateSink<'_> {
    pub(crate) fn take_error(&mut self) -> Option<io::Error> {
        match self {
            Self::File(sink) => sink.take_error(),
            Self::Discard => None,
        }
    }

    pub(crate) fn commit(self) -> io::Result<()> {
        match self {
            Self::File(sink) => sink.commit(),
            Self::Discard => Ok(()),
        }
    }
}

impl GCodeSink for PlateSink<'_> {
    fn write_chunk(&mut self, chunk: &[u8]) -> Result<(), SliceError> {
        match self {
            Self::File(sink) => sink.write_chunk(chunk),
            Self::Discard => Ok(()),
        }
    }

    fn flush(&mut self) -> Result<(), SliceError> {
        match self {
            Self::File(sink) => sink.flush(),
            Self::Discard => Ok(()),
        }
    }
}

fn staging_path(target: &Path) -> Option<PathBuf> {
    let file_name = target.file_name()?;
    let id = NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed);
    let mut name = OsString::from(".");
    name.push(file_name);
    name.push(format!(".ares.{}.{id}.tmp", std::process::id()));
    Some(match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => PathBuf::from(name),
    })
}
