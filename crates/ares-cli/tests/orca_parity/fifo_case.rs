use std::{
    fs::{self, File},
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

pub(crate) fn run(
    bin: &Path,
    cwd: &Path,
    project: &Path,
    args: &[&str],
    (pipe, expected_exit): (bool, i32),
) -> Vec<Value> {
    fs::create_dir(cwd).unwrap();
    fs::create_dir(cwd.join("out")).unwrap();
    let mut command = Command::new("timeout");
    command
        .arg("90s")
        .arg(bin)
        .current_dir(cwd)
        .env("ORCA_JOB_APPDIR", cwd.join("app"))
        .env("ORCA_250_JOB_APPDIR", cwd.join("app"))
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
        Command::new("timeout")
            .args(["30s", "cat"])
            .arg(fifo)
            .stdout(Stdio::from(File::create(&progress).unwrap()))
            .spawn()
            .unwrap()
    });
    command.arg(project);
    fs::write(cwd.join("argv"), format!("{command:?}\n")).unwrap();
    let output = command.output().unwrap();
    fs::write(cwd.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
    fs::write(cwd.join("stdout"), &output.stdout).unwrap();
    fs::write(cwd.join("stderr"), &output.stderr).unwrap();
    if let Some(mut reader) = reader {
        let status = reader.wait().unwrap();
        fs::write(cwd.join("reader-exit"), format!("{:?}\n", status.code())).unwrap();
        fs::remove_file(cwd.join("progress.fifo")).unwrap();
        assert!(
            output.status.code() != Some(expected_exit) || status.success(),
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
