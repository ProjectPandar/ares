use std::{ffi::OsString, fs, path::Path};

use super::super::cli_no_check::{inventory, run};
use super::{OrcaRunner, PROJECT, compare, outputs};
use crate::native_environment;
use crate::runner::stages::{self, Stage};

const BAR_PRESETS: [(&str, &[u8]); 4] = [
    (
        "machine.json",
        include_bytes!("../../../../../tests/parity/cli-saved-project-family/machine.json"),
    ),
    (
        "process.json",
        include_bytes!("../../../../../tests/parity/cli-saved-project-family/process.json"),
    ),
    (
        "pla.json",
        include_bytes!("../../../../../tests/parity/cli-saved-project-family/pla.json"),
    ),
    (
        "petg.json",
        include_bytes!("../../../../../tests/parity/cli-saved-project-family/petg.json"),
    ),
];

const PLATES: [&str; 2] = ["plate_1.gcode", "plate_2.gcode"];

#[test]
fn omission_preserves_both_saved_plates() {
    verify(&[], (81, 16.2));
}

#[test]
fn disable_orientation_preserves_both_saved_plates() {
    verify(&["--orient", "0"], (81, 16.2));
}

#[test]
fn force_orientation_changes_both_saved_plates() {
    verify(&["--orient", "1"], (30, 6.0));
}

#[test]
fn non_unit_scale_enlarges_both_saved_plates() {
    verify(&["--scale", "1.5"], (102, 20.4));
}

#[test]
fn z_rotation_changes_extrusion_xy_on_both_saved_plates() {
    verify(&["--rotate", "90"], (81, 16.2));
}

#[test]
fn orient_before_scale_in_argv_orients_scaled_geometry() {
    verify(&["--orient", "1", "--scale", "1.5"], (45, 9.0));
}

#[test]
fn scale_before_orient_in_argv_orients_scaled_geometry() {
    verify(&["--scale", "1.5", "--orient", "1"], (45, 9.0));
}

#[test]
fn orient_before_rotation_in_argv_orients_rotated_geometry() {
    verify(&["--orient", "1", "--rotate", "90"], (57, 11.4));
}

#[test]
fn rotation_before_orient_in_argv_orients_rotated_geometry() {
    verify(&["--rotate", "90", "--orient", "1"], (57, 11.4));
}

fn verify(options: &[&str], (layers, max_z): (usize, f64)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("all-plate saved transforms Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-all-plate-transforms-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let saved = root.join("asymmetric.3mf");
    fs::write(&saved, asymmetric_two_plate_project()).unwrap();
    let args = |options: &[&str]| {
        options
            .iter()
            .copied()
            .chain(["--slice", "0", "--outputdir", "out"])
            .map(OsString::from)
            .chain([saved.clone().into_os_string()])
            .collect::<Vec<_>>()
    };
    let argv = args(options);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = slice(runner.bin(), &root, "native", &argv);
    let replay = slice(runner.bin(), &root, "native-replay", &argv);
    compare(&native, &replay, true, &root);
    for (name, gcode) in PLATES.iter().zip(&native.0) {
        let text = std::str::from_utf8(gcode).unwrap();
        let header = format!("; total layer number: {layers}");
        assert!(
            text.lines().any(|line| line == header),
            "{name} at {root:?}"
        );
        let actual_z = text
            .lines()
            .filter_map(|line| line.strip_prefix(";Z:"))
            .map(|z| z.parse::<f64>().unwrap())
            .reduce(f64::max);
        assert_eq!(actual_z, Some(max_z), "{name} at {root:?}");
    }
    if matches!(options, ["--orient", "0"] | ["--rotate", "90"]) {
        let omitted = slice(runner.bin(), &root, "native-omitted", &args(&[]));
        if options == ["--orient", "0"] {
            compare(&omitted, &native, true, &root);
        } else {
            for ((name, rotated), omitted) in PLATES.iter().zip(&native.0).zip(&omitted.0) {
                assert!(
                    !xy_extrusions(rotated).eq(xy_extrusions(omitted)),
                    "rotation changes extrusion XY on {name} at {root:?}"
                );
            }
        }
    }
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    compare(&native, &ares, false, &root);
}

fn xy_extrusions(gcode: &[u8]) -> impl Iterator<Item = (&str, &str)> {
    std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .filter_map(|line| {
            let (xy, _) = line.strip_prefix("G1 ")?.split_once(" E")?;
            let mut fields = xy.split_ascii_whitespace();
            Some((
                fields.next()?.strip_prefix('X')?,
                fields.next()?.strip_prefix('Y')?,
            ))
        })
}

fn slice(bin: &Path, root: &Path, engine: &str, argv: &[OsString]) -> (Vec<Vec<u8>>, Vec<u8>) {
    let result = run(bin, root, engine, argv);
    let work = root.join(engine).join("cwd");
    assert_eq!(
        result.status.code(),
        Some(0),
        "{engine} CLI exit at {work:?}: {}",
        String::from_utf8_lossy(&result.stderr),
    );
    assert_eq!(
        inventory(&work.join("out")),
        ["plate_1.gcode", "plate_2.gcode", "result.json"],
        "{work:?}"
    );
    let result = outputs(&work, true, &PLATES);
    let report: serde_json::Value = serde_json::from_slice(&result.1).unwrap();
    assert_eq!(report["return_code"], 0, "{work:?}");
    assert_eq!(report["plate_index"], 0, "{work:?}");
    let ids = report["sliced_plates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|plate| plate["id"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(ids, [1, 2], "{work:?}");
    result
}

#[test]
fn bed_lift_raises_the_rotated_resaved_saved_bar_like_native() {
    verify_ensure(&["--rotate-x", "90", "--ensure-on-bed"], true);
}

#[test]
fn bed_lift_disabled_keeps_the_rotated_resaved_saved_bar_pose() {
    verify_ensure(&["--rotate-x", "90", "--ensure-on-bed=0"], false);
}

#[test]
fn bed_lift_alone_keeps_the_grounded_resaved_saved_bar() {
    verify_ensure(&["--ensure-on-bed"], false);
}

fn verify_ensure(options: &[&str], lifted: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved bed lift Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-bed-lift-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let bar = resaved_tall_bar(&runner, &root);
    let argv = |options: &[&str]| {
        options
            .iter()
            .copied()
            .chain(["--slice", "1", "--outputdir", "out"])
            .map(OsString::from)
            .chain([bar.clone().into_os_string()])
            .collect::<Vec<_>>()
    };
    let native = slice_saved_bar(runner.bin(), &root, "native", &argv(options));
    let control = slice_saved_bar(runner.bin(), &root, "native-control", &argv(&[]));
    let rotated = slice_saved_bar(
        runner.bin(),
        &root,
        "native-rotated",
        &argv(&["--rotate-x", "90"]),
    );
    if lifted {
        assert_ne!(
            native.0[0], rotated.0[0],
            "lift changes the pose at {root:?}"
        );
    } else if options.contains(&"--ensure-on-bed=0") {
        compare(&rotated, &native, true, &root);
    } else {
        compare(&control, &native, true, &root);
    }
    let ares = slice_saved_bar(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv(options),
    );
    compare(&native, &ares, false, &root);
}

fn slice_saved_bar(
    bin: &Path,
    root: &Path,
    engine: &str,
    argv: &[OsString],
) -> (Vec<Vec<u8>>, Vec<u8>) {
    let result = run(bin, root, engine, argv);
    let work = root.join(engine).join("cwd");
    assert_eq!(
        result.status.code(),
        Some(0),
        "{engine} CLI exit at {work:?}: {}",
        String::from_utf8_lossy(&result.stderr),
    );
    assert_eq!(
        inventory(&work.join("out")),
        ["plate_1.gcode", "result.json"],
        "{work:?}"
    );
    outputs(&work, true, &["plate_1.gcode"])
}

fn resaved_tall_bar(runner: &OrcaRunner, root: &Path) -> std::path::PathBuf {
    let export = root.join("export");
    fs::create_dir(&export).unwrap();
    fs::write(export.join("tallbar.stl"), tall_bar_stl()).unwrap();
    for (name, bytes) in BAR_PRESETS {
        fs::write(export.join(name), bytes).unwrap();
    }
    stages::run(
        runner.bin(),
        [
            "--debug",
            "0",
            "--export-3mf",
            "bar.3mf",
            "--load-settings",
            "machine.json;process.json",
            "--load-filaments",
            "pla.json;petg.json",
            "tallbar.stl",
        ]
        .map(str::to_owned),
        Stage::Export,
        &export,
    )
    .unwrap_or_else(|error| panic!("Native resave: {error}; {export:?}"));
    export.join("bar.3mf")
}

fn tall_bar_stl() -> Vec<u8> {
    let (sx, sy, sz) = (10.0f32, 30.0f32, 10.0f32);
    let v = [
        [0.0, 0.0, 0.0],
        [sx, 0.0, 0.0],
        [sx, sy, 0.0],
        [0.0, sy, 0.0],
        [0.0, 0.0, sz],
        [sx, 0.0, sz],
        [sx, sy, sz],
        [0.0, sy, sz],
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
    let mut out = vec![0u8; 80];
    out.extend_from_slice(&(faces.len() as u32).to_le_bytes());
    for face in faces {
        for component in [0.0f32; 3] {
            out.extend_from_slice(&component.to_le_bytes());
        }
        for index in face {
            for component in v[index as usize] {
                out.extend_from_slice(&component.to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

fn asymmetric_two_plate_project() -> Vec<u8> {
    use std::io::{Cursor, Read, Write};

    let mut source = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        if entry.name() == "3D/Objects/cube10.stl_1.model" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let start = xml.find("<mesh>").unwrap();
            let end = xml.find("</mesh>").unwrap() + "</mesh>".len();
            xml.replace_range(
                start..end,
                r#"<mesh><vertices>
<vertex x="0" y="0" z="-5"/><vertex x="11" y="0" z="-5"/>
<vertex x="1" y="7" z="-5"/><vertex x="2" y="1" z="12"/>
</vertices><triangles>
<triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/>
<triangle v1="1" v2="2" v3="3"/><triangle v1="2" v2="0" v3="3"/>
</triangles></mesh>"#,
            );
            output
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}
