#![cfg(target_os = "linux")]
//! Lift type selection for third-party saved projects with mixed filament hops.

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use crate::{artifacts, case_support::cli_run as run, runner::OrcaRunner};

const H2C: &[u8] = include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf");

fn fixture(prefix: &str) -> Option<(OrcaRunner, PathBuf)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    Some((runner, root))
}

fn edit_settings(input: &[u8], machine_hop: &str, filament_hops: &[&str]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            let machine = config["z_hop_types"].as_array().unwrap().len();
            config["z_hop_types"] =
                serde_json::Value::Array(vec![
                    serde_json::Value::String(machine_hop.to_owned());
                    machine
                ]);
            config["filament_z_hop_types"] = serde_json::Value::Array(
                filament_hops
                    .iter()
                    .map(|hop| serde_json::Value::String((*hop).to_owned()))
                    .collect(),
            );
            bytes = serde_json::to_vec(&config).unwrap();
        }
        output
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn lifts(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter(|line| {
            line.starts_with("G17")
                || line.starts_with("G3 Z")
                || (line.starts_with("G1 Z") && line.ends_with("F60000"))
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn third_party_a_lift_modes_match_native() {
    let cases: [(&str, &str, &[&str]); 8] = [
        ("nil-slope-normal", "Normal Lift", &["nil", "Slope Lift"]),
        ("nil-nil-normal", "Normal Lift", &["nil", "nil"]),
        (
            "slope-slope-normal",
            "Normal Lift",
            &["Slope Lift", "Slope Lift"],
        ),
        ("nil-normal-normal", "Normal Lift", &["nil", "Normal Lift"]),
        ("spiral-nil-normal", "Normal Lift", &["Spiral Lift", "nil"]),
        ("nil-slope-spiral", "Spiral Lift", &["nil", "Slope Lift"]),
        ("nil-normal-auto", "Auto Lift", &["nil", "Normal Lift"]),
        ("normal-nil-auto", "Auto Lift", &["Normal Lift", "nil"]),
    ];
    for (label, machine, hops) in cases {
        let Some((runner, root)) = fixture(&format!("third-party-a-{label}-")) else {
            return;
        };
        let input = root.join("model.3mf");
        fs::write(&input, edit_settings(H2C, machine, hops)).unwrap();
        let argv: Vec<std::ffi::OsString> = [
            "--slice",
            "0",
            "--outputdir",
            "out",
            input.to_str().unwrap(),
        ]
        .into_iter()
        .map(std::ffi::OsString::from)
        .collect();
        let native = run(runner.bin(), &root, "native", &argv);
        let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
        assert_eq!(native.status.code(), Some(0), "Native {label}");
        assert_eq!(ares.status.code(), native.status.code(), "exit {label}");
        let native_gcode = fs::read(root.join("native/cwd/out/plate_1.gcode")).unwrap();
        let ares_gcode = fs::read(root.join("ares/cwd/out/plate_1.gcode")).unwrap();
        assert_eq!(
            lifts(&ares_gcode),
            lifts(&native_gcode),
            "lift stream {label}"
        );
    }
}
