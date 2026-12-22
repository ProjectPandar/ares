use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::runner::{
    native_cleanup_abort::{self, AttemptPlan, AttemptResult},
    native_command,
};

pub(crate) fn run_inputs(
    command: &mut Command,
    dir: &Path,
    side: &str,
    inputs: &[impl AsRef<str>],
    temp: &Path,
) -> (Option<i32>, Vec<u8>) {
    fs::create_dir_all(temp).unwrap();
    command.env("TMPDIR", temp);
    if side == "native" && inputs.len() > 1 {
        // OrcaSlicer.cpp:4038-4055 shares a backup path on merge. Reserve it so the
        // worker (bbs_3mf.cpp:9474-9483) cannot recreate 3D/Objects during cleanup
        // (Model.cpp:1147-1158). Model.cpp:1129-1144 tolerates missing backups.
        #[cfg(windows)]
        command.env("TMP", temp).env("TEMP", temp);
        if inputs[0].as_ref().ends_with(".3mf") {
            #[cfg(unix)]
            return run_after_import(command, dir);
        }
        return run_process_with(command, dir, |plan| {
            let backup = backup_dir(&plan.tmp).join("orcaslicer_model");
            fs::File::create_new(backup).unwrap();
        });
    }
    run_process(command, dir)
}

pub(crate) fn run_process(command: &mut Command, dir: &Path) -> (Option<i32>, Vec<u8>) {
    run_process_with(command, dir, |_| {})
}

fn run_process_with(
    command: &mut Command,
    dir: &Path,
    mut prepare: impl FnMut(&AttemptPlan),
) -> (Option<i32>, Vec<u8>) {
    fs::create_dir_all(dir.join("report")).unwrap();
    let output = if native_command::is_native(Path::new(command.get_program())) {
        native_command::run_with(command, &dir.with_extension("oracle"), |plan, child| {
            prepare(plan);
            let child = child.spawn().unwrap();
            let pid = child.id();
            let output = child.wait_with_output().unwrap();
            AttemptResult {
                value: (),
                pid,
                signal: native_cleanup_abort::terminating_signal(&output.status),
                exit_code: output.status.code(),
                stdout: output.stdout,
                stderr: output.stderr,
            }
        })
    } else {
        command.output().unwrap()
    };
    fs::write(dir.with_extension("stdout"), output.stdout).unwrap();
    fs::write(dir.with_extension("stderr"), &output.stderr).unwrap();
    (output.status.code(), output.stderr)
}

fn backup_dir(tmp: &Path) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let uid = tmp.metadata().unwrap().uid();
        let user_dir = tmp.join(format!("orcaslicer_{uid}"));
        fs::create_dir(&user_dir).unwrap();
        user_dir
    }
    #[cfg(windows)]
    {
        tmp.to_path_buf()
    }
}

// A leading 3MF needs origin.txt (bbs_3mf.cpp:1552-1555). Native opens the
// first preset after import but before merge (OrcaSlicer.cpp:2008,2217,2280-2283).
#[cfg(unix)]
fn run_after_import(command: &mut Command, dir: &Path) -> (Option<i32>, Vec<u8>) {
    use std::{io::Write, os::unix::fs::OpenOptionsExt, process::Stdio, sync::mpsc, thread};

    fs::create_dir_all(dir.join("report")).unwrap();
    let stdout_path = dir.with_extension("stdout");
    let stderr_path = dir.with_extension("stderr");
    let output = native_command::run_with(
        command,
        &dir.with_extension("oracle"),
        |plan, command| {
            let preset = dir.parent().unwrap().join("machine.json");
            let original = plan.root.join("machine.json");
            let imported = plan.root.join("imported");
            let backup = backup_dir(&plan.tmp).join("orcaslicer_model");
            fs::rename(&preset, &original).unwrap();
            assert!(
                Command::new("mkfifo")
                    .arg(&preset)
                    .status()
                    .unwrap()
                    .success()
            );
            let stdout_capture = plan.root.join("stdout");
            let stderr_capture = plan.root.join("stderr");
            let mut child = command
                .stdin(Stdio::null())
                .stdout(Stdio::from(fs::File::create(&stdout_capture).unwrap()))
                .stderr(Stdio::from(fs::File::create(&stderr_capture).unwrap()))
                .spawn()
                .unwrap();
            let pid = child.id();
            let status = thread::scope(|scope| {
                let (tx, rx) = mpsc::channel();
                let exited = tx.clone();
                let waiter = scope.spawn(move || {
                    let status = child.wait().unwrap();
                    let _ = exited.send(None);
                    status
                });
                let path = &preset;
                let opener = scope.spawn(move || {
                    let _ = tx.send(Some(fs::OpenOptions::new().write(true).open(path)));
                });
                let Some(opened) = rx.recv().unwrap() else {
                    // Native exited before preset loading. Unblock the writer before restoring the file.
                    let _reader = fs::OpenOptions::new()
                        .read(true)
                        .custom_flags(libc::O_NONBLOCK)
                        .open(&preset)
                        .unwrap();
                    opener.join().unwrap();
                    fs::rename(&original, &preset).unwrap();
                    let status = waiter.join().unwrap();
                    panic!(
                        "Native did not open the machine.json FIFO before exiting in {dir:?} ({:?}): {}",
                        status.code(),
                        String::from_utf8_lossy(&fs::read(&stderr_capture).unwrap())
                    );
                };
                fs::rename(&original, &preset).unwrap();
                let mut writer = opened.unwrap();
                fs::rename(&backup, &imported).unwrap();
                fs::File::create_new(&backup).unwrap();
                writer.write_all(&fs::read(&preset).unwrap()).unwrap();
                drop(writer);
                waiter.join().unwrap()
            });
            AttemptResult {
                value: (),
                pid,
                signal: native_cleanup_abort::terminating_signal(&status),
                exit_code: status.code(),
                stdout: fs::read(&stdout_capture).unwrap(),
                stderr: fs::read(&stderr_capture).unwrap(),
            }
        },
    );
    fs::write(&stdout_path, &output.stdout).unwrap();
    fs::write(&stderr_path, &output.stderr).unwrap();
    (output.status.code(), output.stderr)
}
