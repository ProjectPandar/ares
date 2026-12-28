use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/parity/adaptive-cubic-bodies/k1-stock.3mf")
}

struct RunSpec<'a> {
    outputdir: &'a str,
    selection: &'a str,
    input: Option<&'a str>,
}

fn run_engine(executable: &Path, spec: RunSpec<'_>, root: &Path) -> Output {
    let appdir = root.join("appdir");
    let tmpdir = root.join("tmp");
    let input_name = spec.input.unwrap_or("missing.3mf");
    fs::create_dir_all(&appdir).expect("create appdir");
    fs::create_dir_all(&tmpdir).expect("create tmpdir");
    if spec.input.is_some() {
        fs::copy(fixture(), root.join(input_name)).expect("copy fixture");
    }
    crate::runner::native_command::output(
        Command::new(executable)
            .current_dir(root)
            .env("ORCA_JOB_APPDIR", appdir)
            .env("TMPDIR", tmpdir)
            .args([
                "--slice",
                spec.selection,
                "--outputdir",
                spec.outputdir,
                input_name,
            ]),
    )
}

#[test]
fn selected_project_creates_absent_single_output_directory() {
    let Some(native) = crate::native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let native_root = tempfile::tempdir().expect("native tempdir");
    let ares_root = tempfile::tempdir().expect("ares tempdir");
    let native = run_engine(
        native.as_path(),
        RunSpec {
            outputdir: "out",
            selection: "1",
            input: Some("input.3mf"),
        },
        native_root.path(),
    );
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        RunSpec {
            outputdir: "out",
            selection: "1",
            input: Some("input.3mf"),
        },
        ares_root.path(),
    );

    assert!(native.status.success(), "Native failed: {native:?}");
    assert!(ares.status.success(), "Ares failed: {ares:?}");
    assert!(native_root.path().join("out/plate_1.gcode").is_file());
    assert!(ares_root.path().join("out/plate_1.gcode").is_file());
}

#[test]
fn selected_project_writes_into_existing_output_directory() {
    let Some(native) = crate::native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let native_root = tempfile::tempdir().expect("native tempdir");
    let ares_root = tempfile::tempdir().expect("ares tempdir");
    fs::create_dir(native_root.path().join("out")).expect("native outputdir");
    fs::create_dir(ares_root.path().join("out")).expect("ares outputdir");
    let native = run_engine(
        native.as_path(),
        RunSpec {
            outputdir: "out",
            selection: "1",
            input: Some("input.3mf"),
        },
        native_root.path(),
    );
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        RunSpec {
            outputdir: "out",
            selection: "1",
            input: Some("input.3mf"),
        },
        ares_root.path(),
    );

    assert!(native.status.success(), "Native failed: {native:?}");
    assert!(ares.status.success(), "Ares failed: {ares:?}");
    assert!(native_root.path().join("out/plate_1.gcode").is_file());
    assert!(ares_root.path().join("out/plate_1.gcode").is_file());
}

#[test]
fn selected_all_plates_creates_absent_single_output_directory() {
    let Some(native) = crate::native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let native_root = tempfile::tempdir().expect("native tempdir");
    let ares_root = tempfile::tempdir().expect("ares tempdir");
    let native = run_engine(
        native.as_path(),
        RunSpec {
            outputdir: "missing",
            selection: "0",
            input: Some("input.3mf"),
        },
        native_root.path(),
    );
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        RunSpec {
            outputdir: "missing",
            selection: "0",
            input: Some("input.3mf"),
        },
        ares_root.path(),
    );

    assert!(native.status.success(), "Native failed: {native:?}");
    assert!(ares.status.success(), "Ares failed: {ares:?}");
    assert!(native_root.path().join("missing/plate_1.gcode").is_file());
    assert!(ares_root.path().join("missing/plate_1.gcode").is_file());
    assert!(!native_root.path().join("missing/inner").exists());
    assert!(!ares_root.path().join("missing/inner").exists());
}

#[test]
fn selected_all_plates_rejects_missing_output_grandparent() {
    let Some(native) = crate::native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let native_root = tempfile::tempdir().expect("native tempdir");
    let ares_root = tempfile::tempdir().expect("ares tempdir");
    let native = run_engine(
        native.as_path(),
        RunSpec {
            outputdir: "missing/inner",
            selection: "0",
            input: Some("input.3mf"),
        },
        native_root.path(),
    );
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        RunSpec {
            outputdir: "missing/inner",
            selection: "0",
            input: Some("input.3mf"),
        },
        ares_root.path(),
    );

    assert!(
        !native.status.success(),
        "Native unexpectedly succeeded: {native:?}"
    );
    assert!(
        !ares.status.success(),
        "Ares unexpectedly succeeded: {ares:?}"
    );
    assert_eq!(native.status.code(), ares.status.code());
    for root in [native_root.path(), ares_root.path()] {
        assert!(!root.join("missing").exists());
        assert!(!root.join("missing/inner").exists());
        assert!(!root.join("missing/inner/plate_1.gcode").exists());
    }
}

#[test]
fn selected_project_rejects_missing_output_grandparent() {
    let Some(native) = crate::native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let native_root = tempfile::tempdir().expect("native tempdir");
    let ares_root = tempfile::tempdir().expect("ares tempdir");
    let native = run_engine(
        native.as_path(),
        RunSpec {
            outputdir: "missing/inner",
            selection: "1",
            input: Some("input.3mf"),
        },
        native_root.path(),
    );
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        RunSpec {
            outputdir: "missing/inner",
            selection: "1",
            input: Some("input.3mf"),
        },
        ares_root.path(),
    );

    assert!(
        !native.status.success(),
        "Native unexpectedly succeeded: {native:?}"
    );
    assert!(
        !ares.status.success(),
        "Ares unexpectedly succeeded: {ares:?}"
    );
    assert_eq!(native.status.code(), ares.status.code());
    assert_eq!(native.stdout, ares.stdout);
    assert_eq!(native.stderr, ares.stderr);
    assert_eq!(
        fs::read(native_root.path().join("00000.log")).expect("Native export diagnostic"),
        fs::read(ares_root.path().join("00000.log")).expect("Ares export diagnostic")
    );
    for root in [native_root.path(), ares_root.path()] {
        assert!(!root.join("result.json").exists());
        assert!(!root.join("missing").exists());
        assert!(!root.join("missing/inner/plate_1.gcode").exists());
    }
}

#[test]
fn missing_input_does_not_create_output_directory() {
    let Some(native) = crate::native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let native_root = tempfile::tempdir().expect("native tempdir");
    let ares_root = tempfile::tempdir().expect("ares tempdir");
    let native = run_engine(
        native.as_path(),
        RunSpec {
            outputdir: "out",
            selection: "1",
            input: None,
        },
        native_root.path(),
    );
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        RunSpec {
            outputdir: "out",
            selection: "1",
            input: None,
        },
        ares_root.path(),
    );

    assert_eq!(native.status.success(), ares.status.success());
    assert!(!native.status.success());
    assert!(!native_root.path().join("out").exists());
    assert!(!ares_root.path().join("out").exists());
}

#[test]
fn rejected_plate_does_not_create_output_directory() {
    let Some(native) = crate::native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let native_root = tempfile::tempdir().expect("native tempdir");
    let ares_root = tempfile::tempdir().expect("ares tempdir");
    let native = run_engine(
        native.as_path(),
        RunSpec {
            outputdir: "out",
            selection: "99",
            input: Some("input.3mf"),
        },
        native_root.path(),
    );
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        RunSpec {
            outputdir: "out",
            selection: "99",
            input: Some("input.3mf"),
        },
        ares_root.path(),
    );

    assert_eq!(native.status.success(), ares.status.success());
    assert!(!native.status.success());
    assert!(!native_root.path().join("out").exists());
    assert!(!ares_root.path().join("out").exists());
}
