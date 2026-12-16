use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read},
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    thread,
    time::Duration,
};

use serde_json::Value;

/// Bounded wait for reader EOF after the writer exits. This is the bound
/// previously applied to the reader from spawn, re-anchored to writer exit:
/// reader completion is writer exit followed by pipe EOF.
const READER_EOF_GRACE: Duration = Duration::from_secs(30);

pub(crate) fn run(
    bin: &Path,
    cwd: &Path,
    project: &Path,
    args: &[&str],
    (pipe, expected_exit): (bool, i32),
) -> Vec<Value> {
    fs::create_dir(cwd).unwrap();
    fs::create_dir(cwd.join("out")).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(cwd.join("app"));
    let mut command = Command::new("timeout");
    command
        .arg("90s")
        .arg(bin)
        .current_dir(cwd)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .args(args);
    let progress = cwd.join("progress.ndjson");
    let reader = pipe.then(|| {
        let fifo = cwd.join("progress.fifo");
        assert!(
            Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        command.arg("--pipe").arg(&fifo);
        start_reader(fifo)
    });
    // Rendezvous: the writer is spawned only after the reader holds the
    // FIFO open, so the writer's nonblocking open always finds a reader.
    if let Some(reader) = &reader {
        match reader.ready.recv() {
            Ok(Ok(())) => {}
            Ok(Err(error)) => panic!("FIFO reader at {cwd:?}: {error}"),
            Err(error) => panic!("FIFO reader at {cwd:?}: {error}"),
        }
    }
    command.arg(project);
    fs::write(cwd.join("argv"), format!("{command:?}\n")).unwrap();
    let output = command.output().unwrap();
    fs::write(cwd.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
    fs::write(cwd.join("stdout"), &output.stdout).unwrap();
    fs::write(cwd.join("stderr"), &output.stderr).unwrap();
    if let Some(reader) = reader {
        let (reader_ok, status) = match reader.data.recv_timeout(READER_EOF_GRACE) {
            Ok(Ok(bytes)) => {
                fs::write(&progress, &bytes).unwrap();
                (true, "exit status: 0".to_owned())
            }
            Ok(Err(error)) => {
                fs::write(&progress, b"").unwrap();
                (false, error)
            }
            Err(error) => {
                fs::write(&progress, b"").unwrap();
                (false, format!("{error} (grace {READER_EOF_GRACE:?})"))
            }
        };
        fs::write(
            cwd.join("reader-exit"),
            format!("{:?}\n", reader_ok.then_some(0)),
        )
        .unwrap();
        fs::remove_file(cwd.join("progress.fifo")).unwrap();
        assert!(
            output.status.code() != Some(expected_exit) || reader_ok,
            "FIFO reader at {cwd:?}: {status}"
        );
    }
    assert_eq!(
        output.status.code(),
        Some(expected_exit),
        "{cwd:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    if !pipe {
        return Vec::new();
    }
    let data = fs::read_to_string(progress).unwrap();
    assert!(data.ends_with('\n'), "incomplete NDJSON at {cwd:?}");
    data.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

struct FifoReader {
    data: mpsc::Receiver<Result<Vec<u8>, String>>,
    ready: mpsc::Receiver<Result<(), String>>,
}

/// Ordered-record equivalence for progress pipe streams.
///
/// Upstream progress is a single-slot mailbox drained by a writer
/// thread (`OrcaSlicer.cpp:274,342,370`): the finished update
/// (`:7241`) is followed by the final plate reset
/// `set_plate_info(0, …)` (`:7298`) that zeroes the index/percent
/// fields, so a late wake emits the finished message at reset fields
/// `(0, 0)` with every other field unchanged. That reset variant
/// matches only the final plate's finished record (index equal to the
/// plate count, percent 100) with all remaining fields equal. Ares
/// writes synchronously and always emits the real-plate form.
pub(crate) fn record_matches(native: &Value, ares: &Value) -> bool {
    native == ares || reset_finished(native, ares)
}

fn reset_finished(native: &Value, ares: &Value) -> bool {
    if native["message"] != "Slicing finished"
        || native["plate_index"] != 0
        || native["plate_percent"] != 0
        || ares["plate_percent"] != 100
        || ares["plate_index"] != ares["plate_count"]
    {
        return false;
    }
    let masked = |record: &Value| {
        let mut masked = record.clone();
        if let Some(fields) = masked.as_object_mut() {
            fields.remove("plate_index");
            fields.remove("plate_percent");
        }
        masked
    };
    masked(native) == masked(ares)
}

pub(super) fn start_progress_capture(fifo: PathBuf) -> impl FnOnce() -> Vec<u8> {
    let guard = reader_presence(&fifo).unwrap();
    let mut input = guard.try_clone().unwrap();
    let reader = thread::spawn(move || read_all(&mut input));
    move || {
        // Supply EOF if the CLI exited without opening the FIFO. Keep a read end
        // open so the empty writer also connects after a normal EOF.
        drop(OpenOptions::new().write(true).open(fifo).unwrap());
        drop(guard);
        reader.join().unwrap().unwrap()
    }
}

/// Spawns the reader thread. The ready channel yields once the reader
/// holds the FIFO open; the data channel yields the collected records
/// at EOF, when the last writer closes.
fn start_reader(fifo: PathBuf) -> FifoReader {
    let (data_tx, data_rx) = mpsc::channel();
    let (ready_tx, ready_rx) = mpsc::channel();
    thread::spawn(move || {
        let result = collect(&fifo, &ready_tx);
        let _ = data_tx.send(result);
    });
    FifoReader {
        data: data_rx,
        ready: ready_rx,
    }
}

fn collect(fifo: &Path, ready: &mpsc::Sender<Result<(), String>>) -> Result<Vec<u8>, String> {
    // Presence handle: a nonblocking read-side open that succeeds at
    // once, so the writer's nonblocking open finds a reader. Reads go
    // through this same fd; there is no second open to rendezvous.
    let mut presence = match reader_presence(fifo) {
        Ok(presence) => presence,
        Err(error) => {
            let error = error.to_string();
            let _ = ready.send(Err(error.clone()));
            return Err(error);
        }
    };
    let _ = ready.send(Ok(()));
    read_all(&mut presence)
}

#[cfg(unix)]
fn read_all(presence: &mut File) -> Result<Vec<u8>, String> {
    use std::os::fd::AsRawFd;

    let mut bytes = Vec::new();
    loop {
        let mut pfd = libc::pollfd {
            fd: presence.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let rc = unsafe { libc::poll(&mut pfd, 1, 100) };
        if rc < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error.to_string());
        }
        if rc == 0 {
            continue;
        }
        // POLLHUP arrives only after a writer has connected and left
        // (kernel pipe_poll depends on the writer counter), so a
        // zero-length read before hangup is not EOF.
        let hangup = pfd.revents & (libc::POLLHUP | libc::POLLERR) != 0;
        if drain(presence, &mut bytes, hangup)? {
            return Ok(bytes);
        }
    }
}

/// Reads all currently available records. Returns true when a
/// zero-length read follows hangup (EOF).
fn drain(presence: &mut File, bytes: &mut Vec<u8>, hangup: bool) -> Result<bool, String> {
    let mut buf = [0u8; 8192];
    loop {
        match presence.read(&mut buf) {
            Ok(0) => return Ok(hangup),
            Ok(n) => bytes.extend_from_slice(&buf[..n]),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(false),
            Err(error) => return Err(error.to_string()),
        }
    }
}

#[cfg(not(unix))]
fn read_all(presence: &mut File) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    presence
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

#[cfg(unix)]
fn reader_presence(fifo: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;

    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(fifo)
}

#[cfg(not(unix))]
fn reader_presence(fifo: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).open(fifo)
}
