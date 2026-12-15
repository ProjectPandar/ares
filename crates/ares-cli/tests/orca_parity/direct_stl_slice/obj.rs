use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::Value;

use super::{OrcaRunner, inventory, normalized_gcode, preset_files};

const BOX_VERTICES: [[f32; 3]; 8] = [
    [108.0, 122.0, 0.0],
    [118.0, 122.0, 0.0],
    [118.0, 132.0, 0.0],
    [108.0, 132.0, 0.0],
    [108.0, 122.0, 10.0],
    [118.0, 122.0, 10.0],
    [118.0, 132.0, 10.0],
    [108.0, 132.0, 10.0],
];
const BOX_QUADS: [[usize; 4]; 6] = [
    [0, 3, 2, 1],
    [4, 5, 6, 7],
    [0, 1, 5, 4],
    [1, 2, 6, 5],
    [2, 3, 7, 6],
    [3, 0, 4, 7],
];
const PRESETS: [&str; 3] = ["machine.json", "process.json", "filament-0.json"];
const ARGS: [&str; 10] = [
    "--slice",
    "1",
    "--arrange",
    "1",
    "--outputdir",
    "out",
    "--load-settings",
    "machine.json;process.json",
    "--load-filaments",
    "filament-0.json",
];

#[derive(Clone, Copy)]
enum Expected {
    Slice,
    ModelRead,
}

macro_rules! obj_cases {
    ($($case:ident: $fixture:expr => $expected:ident;)+) => {
        $(
            #[test]
            fn $case() {
                compare(stringify!($case), "model.obj", $fixture.as_bytes(), Expected::$expected);
            }
        )+
    };
}

obj_cases! {
    box_triangles: box_obj(box_triangle_indices()) => Slice;
    face_reference_forms: box_with_mixed_references() => Slice;
    quad_faces: box_obj(BOX_QUADS) => Slice;
    short_face: include_str!("../../../../../tests/parity/model-load/short-face.obj") => ModelRead;
    long_face: include_str!("../../../../../tests/parity/model-load/long-face.obj") => ModelRead;
    out_of_range_position: include_str!("../../../../../tests/parity/model-load/out-of-range-position.obj") => ModelRead;
    empty_mesh: include_str!("../../../../../tests/parity/model-load/empty-mesh.obj") => ModelRead;
}

fn box_triangle_indices() -> impl Iterator<Item = [usize; 3]> {
    BOX_QUADS
        .into_iter()
        .flat_map(|[a, b, c, d]| [[a, b, c], [a, c, d]])
}

fn box_obj<const N: usize>(faces: impl IntoIterator<Item = [usize; N]>) -> String {
    let mut obj = String::new();
    write_vertices(&mut obj, &BOX_VERTICES);
    write_faces(&mut obj, faces);
    obj
}

fn box_with_mixed_references() -> String {
    let mut obj = String::from("# untextured box\r\n\t \r\n ");
    write_vertices(&mut obj, &BOX_VERTICES[..4]);
    // The first two faces are relative to four positions, not the final eight.
    obj.push_str("vt 0 0\nvn 0 0 -1\no base\ng bottom\n\tf -4/-1/-1 -1//-1 -2/1\nf -4 -2 -3\n");
    write_vertices(&mut obj, &BOX_VERTICES[4..]);
    obj.push_str("o shell\ng walls\n");
    write_faces(&mut obj, box_triangle_indices().skip(2));
    obj
}

fn write_vertices(obj: &mut String, vertices: &[[f32; 3]]) {
    for [x, y, z] in vertices {
        writeln!(obj, "v {x} {y} {z}").unwrap();
    }
}

fn write_faces<const N: usize>(obj: &mut String, faces: impl IntoIterator<Item = [usize; N]>) {
    for face in faces {
        obj.push('f');
        for index in face {
            write!(obj, " {}", index + 1).unwrap();
        }
        obj.push('\n');
    }
}

#[test]
fn stl_twin() {
    let mut stl = vec![0; 80];
    stl.extend(12_u32.to_le_bytes());
    for face in box_triangle_indices() {
        stl.extend([0; 12]);
        for index in face {
            for coordinate in BOX_VERTICES[index] {
                stl.extend(coordinate.to_le_bytes());
            }
        }
        stl.extend([0; 2]);
    }
    compare("stl_twin", "model.stl", &stl, Expected::Slice);
}

fn compare(case: &str, filename: &str, bytes: &[u8], expected: Expected) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("case.txt"), case).unwrap();
    preset_files(root, "Creality", "Creality Ender-3 0.4 nozzle");
    let native = run(root, "native", runner.bin(), (filename, bytes), expected);
    let ares = run(
        root,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        (filename, bytes),
        expected,
    );
    if matches!(expected, Expected::Slice) {
        assert!(
            normalized_gcode(&ares.join("plate_1.gcode"))
                == normalized_gcode(&native.join("plate_1.gcode")),
            "whole G-code differs: {root:?}",
        );
    }
}

fn run(
    root: &Path,
    engine: &str,
    bin: &Path,
    (filename, bytes): (&str, &[u8]),
    expected: Expected,
) -> PathBuf {
    let cwd = root.join(engine);
    let out = cwd.join("out");
    let tmp = cwd.join("tmp");
    fs::create_dir_all(&out).unwrap();
    fs::create_dir(&tmp).unwrap();
    fs::write(cwd.join(filename), bytes).unwrap();
    for preset in PRESETS {
        fs::copy(root.join(preset), cwd.join(preset)).unwrap();
    }
    let argv = [ARGS.as_slice(), &[filename]].concat();
    fs::write(cwd.join("argv.txt"), argv.join("\n")).unwrap();
    let output = Command::new(bin)
        .current_dir(&cwd)
        .env("TMPDIR", tmp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(argv)
        .output()
        .unwrap();
    let status = output.status.code();
    fs::write(cwd.join("exit"), format!("{}\n", status.unwrap())).unwrap();
    fs::write(cwd.join("stdout.log"), output.stdout).unwrap();
    fs::write(cwd.join("stderr.log"), output.stderr).unwrap();

    let (exit, code, files): (_, _, &[_]) = match expected {
        Expected::Slice => (0, 0, &["plate_1.gcode", "result.json"]),
        Expected::ModelRead => (250, -6, &["result.json"]),
    };
    assert_eq!(status, Some(exit), "{cwd:?}: unexpected exit");
    assert_eq!(inventory(&out), files, "{out:?}: unexpected outputs");
    assert!(!cwd.join("plate_1.gcode").exists(), "{cwd:?}");
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], code, "{out:?}: unexpected report");
    if matches!(expected, Expected::Slice) {
        assert!(fs::metadata(out.join("plate_1.gcode")).unwrap().len() > 0);
    }
    out
}
