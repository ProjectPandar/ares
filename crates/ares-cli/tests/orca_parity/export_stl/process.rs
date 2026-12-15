use std::{fs, path::Path, process::Command};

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
        #[cfg(unix)]
        let temp = {
            use std::os::unix::fs::MetadataExt;
            let uid = temp.metadata().unwrap().uid();
            let user_dir = temp.join(format!("orcaslicer_{uid}"));
            fs::create_dir(&user_dir).unwrap();
            user_dir
        };
        let backup = temp.join("orcaslicer_model");
        if inputs[0].as_ref().ends_with(".3mf") {
            #[cfg(unix)]
            return run_after_import(command, dir, &backup);
        } else {
            fs::File::create_new(backup).unwrap();
        }
    }
    run_process(command, dir)
}

pub(crate) fn run_process(command: &mut Command, dir: &Path) -> (Option<i32>, Vec<u8>) {
    fs::create_dir_all(dir.join("report")).unwrap();
    let output = command.output().unwrap();
    fs::write(dir.with_extension("stdout"), output.stdout).unwrap();
    fs::write(dir.with_extension("stderr"), &output.stderr).unwrap();
    (output.status.code(), output.stderr)
}

// A leading 3MF needs origin.txt (bbs_3mf.cpp:1552-1555). Native opens the
// first preset after import but before merge (OrcaSlicer.cpp:2008,2217,2280-2283).
#[cfg(unix)]
fn run_after_import(command: &mut Command, dir: &Path, backup: &Path) -> (Option<i32>, Vec<u8>) {
    use std::{io::Write, os::unix::fs::OpenOptionsExt, process::Stdio, sync::mpsc, thread};

    fs::create_dir_all(dir.join("report")).unwrap();
    let preset = dir.parent().unwrap().join("machine.json");
    let original = dir.join("tmp/machine.json");
    fs::rename(&preset, &original).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(&preset)
            .status()
            .unwrap()
            .success()
    );
    let stderr = dir.with_extension("stderr");
    let mut child = command
        .stdin(Stdio::null())
        .stdout(fs::File::create(dir.with_extension("stdout")).unwrap())
        .stderr(fs::File::create(&stderr).unwrap())
        .spawn()
        .unwrap();
    let code = thread::scope(|scope| {
        let (tx, rx) = mpsc::channel();
        let exited = tx.clone();
        let waiter = scope.spawn(move || {
            let status = child.wait();
            let _ = exited.send(None);
            status.unwrap().code()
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
            let code = waiter.join().unwrap();
            panic!(
                "Native did not open the machine.json FIFO before exiting in {dir:?} ({code:?}): {}",
                String::from_utf8_lossy(&fs::read(&stderr).unwrap())
            );
        };
        fs::rename(&original, &preset).unwrap();
        let mut writer = opened.unwrap();
        fs::rename(backup, dir.join("tmp/imported")).unwrap();
        fs::File::create_new(backup).unwrap();
        writer.write_all(&fs::read(&preset).unwrap()).unwrap();
        drop(writer);
        waiter.join().unwrap()
    });
    (code, fs::read(stderr).unwrap())
}
