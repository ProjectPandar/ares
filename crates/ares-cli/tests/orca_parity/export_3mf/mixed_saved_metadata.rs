#![cfg(target_os = "linux")]
use std::{fs, path::Path, process::Command};

use md5::{Digest, Md5};

use super::{OrcaRunner, archive_members, compare_archive_members, geometry_3mf};
use crate::{load_settings_cli::banner_normalized, runner::repo_root};
#[path = "multiple_saved.rs"]
mod multiple_saved;
#[path = "plain_mixed_instances.rs"]
mod plain_mixed_instances;
#[path = "saved_extra_members.rs"]
mod saved_extra_members;
#[path = "saved_shared_root_model.rs"]
mod saved_shared_root_model;

fn compat(name: &str) -> String {
    repo_root()
        .join("tests/parity/validation/cli-exit/compat17")
        .join(name)
        .display()
        .to_string()
}

fn cube_mesh() -> String {
    let mut mesh = String::from("<mesh><vertices>");
    for [x, y, z] in [
        [0, 0, 0],
        [10, 0, 0],
        [10, 10, 0],
        [0, 10, 0],
        [0, 0, 10],
        [10, 0, 10],
        [10, 10, 10],
        [0, 10, 10],
    ] {
        mesh.push_str(&format!(r#"<vertex x="{x}" y="{y}" z="{z}"/>"#));
    }
    mesh.push_str(
        "</vertices><triangles>\
         <triangle v1=\"0\" v2=\"2\" v3=\"1\"/><triangle v1=\"0\" v2=\"3\" v3=\"2\"/>\
         <triangle v1=\"4\" v2=\"5\" v3=\"6\"/><triangle v1=\"4\" v2=\"6\" v3=\"7\"/>\
         <triangle v1=\"0\" v2=\"1\" v3=\"5\"/><triangle v1=\"0\" v2=\"5\" v3=\"4\"/>\
         <triangle v1=\"1\" v2=\"2\" v3=\"6\"/><triangle v1=\"1\" v2=\"6\" v3=\"5\"/>\
         <triangle v1=\"2\" v2=\"3\" v3=\"7\"/><triangle v1=\"2\" v2=\"7\" v3=\"6\"/>\
         <triangle v1=\"3\" v2=\"0\" v3=\"4\"/><triangle v1=\"3\" v2=\"4\" v3=\"7\"/>\
         </triangles></mesh>",
    );
    mesh
}

fn plain_3mf() -> Vec<u8> {
    let model = format!(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" name="cube">{}</object></resources><build><item objectid="1"/></build></model>"#,
        cube_mesh()
    );
    geometry_3mf(&model)
}

struct Pair {
    name: &'static str,
    saved: Option<&'static str>,
    extra: &'static str,
    plain: bool,
}

const PAIRS: [Pair; 4] = [
    Pair {
        name: "saved-stl",
        saved: Some("tests/parity/saved-nonordinary-volumes/modifier.3mf"),
        extra: "tests/parity/cube10.stl",
        plain: false,
    },
    Pair {
        name: "saved-nested-stl",
        saved: Some(
            "tests/parity/3mf-import-production-components/nested-production-submodel-control.3mf",
        ),
        extra: "tests/parity/cli-info/cube10-flipped.stl",
        plain: false,
    },
    Pair {
        name: "saved-obj",
        saved: Some("tests/parity/brim-flow-ratio-state/target.3mf"),
        extra: "tests/parity/export-stl-direct/cube.obj",
        plain: false,
    },
    Pair {
        name: "plain-stl",
        saved: None,
        extra: "tests/parity/cube10.stl",
        plain: true,
    },
];

const VARIANTS: [(&str, &[&str]); 4] = [
    ("plain", &[]),
    ("slice0", &["--slice", "0"]),
    ("arrange", &["--arrange", "1"]),
    ("slice0-arrange", &["--slice", "0", "--arrange", "1"]),
];

fn compare_cell(runner: &OrcaRunner, pair: &Pair, variant: &str, flags: &[&str]) {
    let dir = runner.work_dir().join(format!("{}-{variant}", pair.name));
    fs::create_dir_all(&dir).unwrap();
    let first = if let Some(saved) = pair.saved {
        fs::copy(repo_root().join(saved), dir.join("saved.3mf")).unwrap();
        "saved.3mf".to_owned()
    } else {
        fs::write(dir.join("model.3mf"), plain_3mf()).unwrap();
        "model.3mf".to_owned()
    };
    let extra_name = Path::new(pair.extra).file_name().unwrap().to_str().unwrap();
    fs::copy(repo_root().join(pair.extra), dir.join(extra_name)).unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        let mut command = Command::new(bin);
        command
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--debug", "0", "--export-3mf", "export.3mf"]);
        if pair.plain {
            command
                .args([
                    "--load-settings",
                    &format!(
                        "{};{}",
                        compat("machine-same-name.json"),
                        compat("process-compatible-including.json")
                    ),
                ])
                .args(["--load-filaments", &compat("filament-generic-pla.json")]);
        }
        command.args(flags).arg(&first).arg(extra_name);
        command.output().unwrap()
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = normalized_archive(&path);
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    let actual = normalized_archive(&path);
    compare_archive_members(&expected, &actual, &path);
}

fn normalized_archive(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut members = archive_members(path);
    let gcode = members
        .iter()
        .find(|(name, _)| name.ends_with(".gcode"))
        .map(|(_, bytes)| banner_normalized(bytes));
    if let Some(gcode) = gcode {
        let digest = format!("{:X}", Md5::digest(&gcode)).into_bytes();
        for (name, bytes) in &mut members {
            if name.ends_with(".gcode") {
                *bytes = gcode.clone();
            } else if name.ends_with(".gcode.md5") {
                *bytes = digest.clone();
            }
        }
    }
    members
}

#[test]
fn mixed_saved_metadata_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for pair in &PAIRS {
        for (variant, flags) in VARIANTS {
            compare_cell(&runner, pair, variant, flags);
        }
    }
}
