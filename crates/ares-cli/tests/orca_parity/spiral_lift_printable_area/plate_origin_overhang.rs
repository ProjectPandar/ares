//! Auto-lift overhang queries on a non-zero plate origin (`GCode.cpp:10735-10790`,
//! `Print.cpp:876-893,7135-7140`, `PrintObject.cpp:4650-4658`).
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use serde_json::json;

use crate::{
    artifacts, golden,
    load_settings_cli::preset_files,
    runner::{OrcaRunner, native_command, repo_root},
};

fn run_native(command: &mut Command, root: &Path, label: &str) -> Output {
    if native_command::is_native(Path::new(command.get_program())) {
        let capture = root.with_file_name(format!(
            "{}.{label}.oracle",
            root.file_name().unwrap().to_string_lossy()
        ));
        native_command::run(command, &capture)
    } else {
        command.output().unwrap()
    }
}

#[test]
fn overhang_on_second_plate_keeps_native_spiral_auto_lift() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("plate-origin-overhang-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let settings = format!("{};{}", presets[0], presets[1]);
    let filament = &presets[2];
    fs::copy(
        repo_root().join("tests/parity/overhang.stl"),
        root.join("overhang.stl"),
    )
    .unwrap();
    let item = json!({
        "path": "overhang.stl",
        "count": 1,
        "filaments": [1],
        "pos_x": [128],
        "pos_y": [128]
    });
    fs::write(
        root.join("list.json"),
        json!({
            "plates": [
                {"plate_name": "p1", "need_arrange": false, "objects": [item.clone()]},
                {"plate_name": "p2", "need_arrange": false, "objects": [item]}
            ]
        })
        .to_string(),
    )
    .unwrap();

    let mut export = Command::new(runner.bin());
    export.current_dir(&root).args([
        "--load-assemble-list",
        "list.json",
        "--load-settings",
        &settings,
        "--load-filaments",
        filament,
        "--export-3mf",
        "project.3mf",
    ]);
    let exported = run_native(&mut export, &root, "export");
    assert!(
        exported.status.success(),
        "native export failed in {}: {}",
        root.display(),
        String::from_utf8_lossy(&exported.stderr)
    );

    for plate in [1, 2] {
        let plate_arg = plate.to_string();
        let native_dir = root.join(format!("native-p{plate}"));
        let ares_dir = root.join(format!("ares-p{plate}"));
        fs::create_dir(&native_dir).unwrap();
        fs::create_dir(&ares_dir).unwrap();

        let mut native_cmd = Command::new(runner.bin());
        native_cmd
            .current_dir(&root)
            .args(["--slice", &plate_arg, "--outputdir"])
            .arg(&native_dir)
            .arg("project.3mf");
        let native_out = run_native(&mut native_cmd, &root, &format!("native-p{plate}"));
        assert!(
            native_out.status.success(),
            "native slice plate {plate} failed in {}: {}",
            root.display(),
            String::from_utf8_lossy(&native_out.stderr)
        );

        let ares_out = Command::new(env!("CARGO_BIN_EXE_ares"))
            .current_dir(&root)
            .args(["--slice", &plate_arg, "--outputdir"])
            .arg(&ares_dir)
            .arg("project.3mf")
            .output()
            .unwrap();
        assert!(
            ares_out.status.success(),
            "ares slice plate {plate} failed in {}: {}",
            root.display(),
            String::from_utf8_lossy(&ares_out.stderr)
        );

        let file = format!("plate_{plate}.gcode");
        let native_gcode = fs::read_to_string(native_dir.join(&file)).unwrap();
        let ares_gcode = fs::read_to_string(ares_dir.join(&file)).unwrap();
        if plate == 2 {
            assert!(
                native_gcode.contains("G3 Z10.6 ") && native_gcode.contains("G3 Z10.8 "),
                "Native plate 2 must emit overhang-triggered spiral lifts in {}",
                root.display()
            );
        }
        if let Err(diff) = golden::compare_ordered_bytes_generator_only(
            native_gcode.as_bytes(),
            ares_gcode.as_bytes(),
        ) {
            panic!(
                "plate {plate} complete G-code mismatch in {}: {diff}",
                root.display()
            );
        }
    }
}
