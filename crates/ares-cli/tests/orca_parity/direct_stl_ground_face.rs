#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::super::{
    cli_no_check::run,
    direct_stl_slice::{inventory, normalized_gcode, normalized_report},
};
use crate::{artifacts, load_settings_cli::preset_files, runner::OrcaRunner};

#[test]
fn cli_direct_stl_ground_face_transforms_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("direct-stl-ground-face-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    let settings = presets[..2].join(";");
    let input = root.join("prism.stl");
    fs::write(&input, rectangular_prism_stl()).unwrap();
    let cases = [
        ("control", None),
        ("largest", Some("--ground-largest-face")),
        ("normal", Some("--ground-face-normal=1,0,0")),
        ("point", Some("--ground-face-point=20,5,20")),
    ];
    let mut native_outputs = Vec::new();
    for (name, option) in cases {
        eprintln!("ground-face-case: {name}");
        let argv = arguments(&settings, &presets[2], &input, option);
        let case_root = root.join(name);
        let native = run(runner.bin(), &case_root, "native", &argv);
        let cwd = case_root.join("native/cwd");
        assert_eq!(
            native.status.code(),
            Some(0),
            "Native {name}: {case_root:?}"
        );
        assert_eq!(
            inventory(&cwd.join("out")),
            ["plate_1.gcode", "result.json"],
            "Native {name}: {case_root:?}"
        );
        let report: Value =
            serde_json::from_slice(&fs::read(cwd.join("out/result.json")).unwrap()).unwrap();
        assert_eq!(report["return_code"], 0, "Native {name}: {case_root:?}");
        native_outputs.push((
            name,
            option,
            argv,
            cwd.clone(),
            normalized_gcode(&case_root.join("native/cwd/out/plate_1.gcode")),
            normalized_report(&cwd.join("out")),
        ));
    }

    let control = &native_outputs[0].4;
    for (name, _, _, _, gcode, _) in &native_outputs[1..] {
        assert_ne!(
            gcode, control,
            "Native {name} did not change the control G-code"
        );
    }

    let mut ares_outputs = Vec::new();
    for (name, option, argv, _, _, _) in &native_outputs {
        let case_root = root.join(name);
        let ares = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root,
            "ares",
            argv,
        );
        let cwd = case_root.join("ares/cwd");
        ares_outputs.push((*name, *option, ares, cwd));
    }

    let mut failures = Vec::new();
    for (name, option, ares, cwd) in ares_outputs {
        let native = native_outputs
            .iter()
            .find(|(native_name, _, _, _, _, _)| *native_name == name)
            .unwrap();
        if ares.status.code() != Some(0) {
            failures.push(format!(
                "Ares {name} {option:?} exited {:?}: {cwd:?}",
                ares.status
            ));
            continue;
        }
        if inventory(&cwd.join("out")) != inventory(&native.3.join("out")) {
            failures.push(format!("Ares inventory differs for {name}: {cwd:?}"));
            continue;
        }
        if normalized_report(&cwd.join("out")) != native.5 {
            failures.push(format!("Ares report differs for {name}: {cwd:?}"));
            continue;
        }
        if normalized_gcode(&cwd.join("out/plate_1.gcode")) != native.4 {
            failures.push(format!("Ares G-code differs for {name}: {cwd:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "ground-face parity failures:\n{}",
        failures.join("\n")
    );
}

fn arguments(settings: &str, filament: &str, input: &Path, option: Option<&str>) -> Vec<OsString> {
    [
        Some("--slice"),
        Some("0"),
        Some("--arrange"),
        Some("1"),
        option,
        Some("--outputdir"),
        Some("out"),
        Some("--load-settings"),
        Some(settings),
        Some("--load-filaments"),
        Some(filament),
        input.to_str(),
    ]
    .into_iter()
    .flatten()
    .map(OsString::from)
    .collect()
}

pub(super) fn rectangular_prism_stl() -> Vec<u8> {
    let vertices = [
        [0.0_f32, 0.0, 0.0],
        [20.0, 0.0, 0.0],
        [20.0, 20.0, 0.0],
        [0.0, 20.0, 0.0],
        [0.0, 0.0, 40.0],
        [20.0, 0.0, 40.0],
        [20.0, 20.0, 40.0],
        [0.0, 20.0, 40.0],
    ];
    let faces = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let mut bytes = vec![0; 80];
    bytes.extend(12_u32.to_le_bytes());
    for face in faces {
        bytes.extend([0; 12]);
        for index in face {
            for coordinate in vertices[index] {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0; 2]);
    }
    bytes
}
