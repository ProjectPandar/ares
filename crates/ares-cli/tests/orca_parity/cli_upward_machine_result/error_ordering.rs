use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn inject_upward_machine(src: &[u8]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(src)).unwrap();
    let mut out = Vec::new();
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut out));
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            if name == "Metadata/project_settings.config" {
                let mut doc: Value = serde_json::from_slice(&bytes).unwrap();
                doc["upward_compatible_machine"] = json!(["Bambu Lab X1E 0.4 nozzle"]);
                bytes = serde_json::to_vec_pretty(&doc).unwrap();
            }
            writer
                .start_file(name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(&bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    out
}

fn run_side(
    base: &Path,
    side: &str,
    bin: &Path,
    args: &[&str],
    files: &[(&str, &[u8])],
) -> (i32, Vec<u8>) {
    let cwd = base.join(side);
    let tmp = cwd.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    for (name, bytes) in files {
        fs::write(cwd.join(name), bytes).unwrap();
    }
    let appdir = crate::orca_job_appdir::job_appdir(base.join(format!("{side}-app")));
    let mut cmd = Command::new(bin);
    cmd.current_dir(&cwd)
        .env("TMPDIR", &tmp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .args(["--debug", "0", "--outputdir", "."])
        .args(args);
    let output = if crate::runner::native_command::is_native(Path::new(cmd.get_program())) {
        let capture = cwd.with_file_name(format!("{side}.native.oracle"));
        crate::runner::native_command::run(&mut cmd, &capture)
    } else {
        cmd.output().unwrap()
    };
    let code = output.status.code().unwrap_or(-1);
    let result = fs::read(cwd.join("result.json")).unwrap();
    (code, result)
}

fn compare_result(
    (root, runner): (&Path, &OrcaRunner),
    case: &str,
    args: &[&str],
    files: &[(&str, &[u8])],
    (expected_code, expect_upward): (i32, bool),
) {
    let base = root.join(case);
    let (native_code, native_result) = run_side(&base, "native", runner.bin(), args, files);
    assert_eq!(native_code, expected_code, "Native {case} exit code");
    let native_json: Value = serde_json::from_slice(&native_result).unwrap();
    assert_eq!(
        native_json
            .as_object()
            .unwrap()
            .contains_key("upward_compatible_machine"),
        expect_upward,
        "Native {case} upward_compatible_machine presence"
    );

    let (ares_code, ares_result) = run_side(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        args,
        files,
    );
    assert_eq!(ares_code, native_code, "Ares {case} exit code");
    assert_eq!(
        result_comparison_bytes(&ares_result),
        result_comparison_bytes(&native_result),
        "result.json differs for {case}"
    );
}

#[test]
fn upward_compatible_machine_matches_native_on_repetitions_and_process_incompat() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("upward-error-ordering");
    let repo = repo_root();
    let one_plate = inject_upward_machine(
        &fs::read(repo.join("tests/parity/mesh-edge-pairing/cube-control.3mf")).unwrap(),
    );
    let two_plates = inject_upward_machine(
        &fs::read(repo.join("tests/parity/custom-gcode-overview/two-plates.3mf")).unwrap(),
    );
    let incompat_proc = serde_json::to_vec_pretty(&json!({
        "type": "process",
        "name": "Incompat Process Ordering Guard",
        "from": "user",
        "compatible_printers": ["Nonexistent Printer 999 0.4 nozzle"],
        "layer_height": "0.2"
    }))
    .unwrap();

    compare_result(
        (&root, &runner),
        "slice0-rep2-1p",
        &["--slice", "0", "--repetitions", "2", "saved.3mf"],
        &[("saved.3mf", &one_plate)],
        (254, true),
    );
    compare_result(
        (&root, &runner),
        "slice0-rep2-2p",
        &["--slice", "0", "--repetitions", "2", "saved.3mf"],
        &[("saved.3mf", &two_plates)],
        (254, true),
    );
    compare_result(
        (&root, &runner),
        "export3mf-slice0-rep2",
        &[
            "--slice",
            "0",
            "--repetitions",
            "2",
            "--export-3mf",
            "out.3mf",
            "saved.3mf",
        ],
        &[("saved.3mf", &one_plate)],
        (254, true),
    );
    compare_result(
        (&root, &runner),
        "export3mf-slice0-incompat-proc",
        &[
            "--load-settings",
            "incompat.json",
            "--slice",
            "0",
            "--export-3mf",
            "out.3mf",
            "saved.3mf",
        ],
        &[("saved.3mf", &one_plate), ("incompat.json", &incompat_proc)],
        (239, false),
    );
    compare_result(
        (&root, &runner),
        "slice0-incompat-proc",
        &[
            "--load-settings",
            "incompat.json",
            "--slice",
            "0",
            "saved.3mf",
        ],
        &[("saved.3mf", &one_plate), ("incompat.json", &incompat_proc)],
        (239, false),
    );
}
