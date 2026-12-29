//! `native_command::Command` routes the official oracle through the capped cleanup rerun.
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::native_command;

fn fake_oracle(root: &Path) -> (PathBuf, PathBuf) {
    let script = root.join("fake-oracle.sh");
    fs::write(
        &script,
        r#"#!/bin/sh
count=0
if [ -f "$FAKE_COUNTER" ]; then count=$(cat "$FAKE_COUNTER"); fi
count=$((count + 1))
echo "$count" > "$FAKE_COUNTER"
if [ "$count" -eq 1 ]; then
  echo "terminate called after throwing an instance of 'boost::filesystem::filesystem_error'" >&2
  echo '  what():  boost::filesystem::remove: Directory not empty [system:39]: "3D"' >&2
  kill -ABRT $$
fi
if [ "$FAKE_STATUS" = "1" ]; then exit 0; fi
mkdir -p out
echo "clean gcode" > out/plate_1.gcode
echo "clean stdout"
"#,
    )
    .unwrap();
    make_executable(&script);
    (script, root.join("count"))
}

#[cfg(unix)]
fn make_executable(path: &Path) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).unwrap();
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) {}

fn child() {
    let root = PathBuf::from(std::env::var_os("NATIVE_COMMAND_TYPE_ROOT").unwrap());
    let fake = PathBuf::from(std::env::var_os("ARES_ORCA_BIN").unwrap());
    let cwd = root.join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::write(cwd.join("input.3mf"), b"input").unwrap();
    let counter = root.join("count");
    let output = native_command::Command::new(&fake)
        .current_dir(&cwd)
        .env("FAKE_COUNTER", &counter)
        .env("FAKE_STATUS", "0")
        .args(["--slice", "1", "--outputdir", "out", "input.3mf"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"clean stdout\n");
    assert_eq!(output.stderr, b"");
    assert_eq!(
        fs::read(cwd.join("out/plate_1.gcode")).unwrap(),
        b"clean gcode\n"
    );
    let artifact = cwd.with_extension("oracle");
    assert!(artifact.join("oracle-incident.json").is_file());
    let marker: serde_json::Value =
        serde_json::from_slice(&fs::read(artifact.join("oracle-incident.json")).unwrap()).unwrap();
    assert_eq!(marker["attempts"].as_array().unwrap().len(), 2);

    let status_cwd = root.join("status");
    fs::create_dir_all(status_cwd.join("out")).unwrap();
    fs::write(status_cwd.join("input.3mf"), b"input").unwrap();
    fs::remove_file(&counter).unwrap();
    let status = native_command::Command::new(&fake)
        .current_dir(&status_cwd)
        .env("FAKE_COUNTER", &counter)
        .env("FAKE_STATUS", "1")
        .args(["--slice", "1", "--outputdir", "out", "input.3mf"])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(
        status_cwd
            .with_extension("oracle")
            .join("oracle-incident.json")
            .is_file()
    );

    let mut passthrough = native_command::Command::new("/bin/sh");
    passthrough
        .envs([("PASSTHROUGH", "1")])
        .env_clear()
        .stdin(std::process::Stdio::null())
        .arg("-c")
        .arg("exit 0");
    let output = passthrough.output().unwrap();
    assert!(output.status.success());
}

#[test]
fn command_output_and_status_rerun_the_exact_cleanup_abort_once() {
    if std::env::var_os("NATIVE_COMMAND_TYPE_CHILD").is_some() {
        child();
        return;
    }
    let root = tempfile::Builder::new()
        .prefix("native-command-type-")
        .tempdir()
        .unwrap();
    let (fake, _) = fake_oracle(root.path());
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "runner::native_command_tests::command_output_and_status_rerun_the_exact_cleanup_abort_once",
            "--nocapture",
        ])
        .env("NATIVE_COMMAND_TYPE_CHILD", "1")
        .env("NATIVE_COMMAND_TYPE_ROOT", root.path())
        .env("ARES_ORCA_BIN", &fake)
        .env("ARES_ORCA_NATIVE_BIN", &fake)
        .env("ARES_ORCA_RESOURCES_DIR", root.path())
        .env("ARES_PARITY_ARTIFACT_ROOT", root.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "child failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
