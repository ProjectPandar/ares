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
    ShortFace,
    LongFace,
    InvalidIndex,
    Empty,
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
    short_face: include_str!("../../../../../tests/parity/model-load/short-face.obj") => ShortFace;
    long_face: include_str!("../../../../../tests/parity/model-load/long-face.obj") => LongFace;
    out_of_range_position: include_str!("../../../../../tests/parity/model-load/out-of-range-position.obj") => InvalidIndex;
    empty_mesh: include_str!("../../../../../tests/parity/model-load/empty-mesh.obj") => Empty;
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

#[test]
fn empty_mesh_debug_zero_suppresses_log() {
    compare_with_flags(
        "empty_mesh_debug_zero",
        "model.obj",
        include_str!("../../../../../tests/parity/model-load/empty-mesh.obj").as_bytes(),
        Expected::Empty,
        &["--debug", "0"],
    );
}

#[test]
fn empty_mesh_logfile_redirects_record() {
    compare_with_flags(
        "empty_mesh_logfile",
        "model.obj",
        include_str!("../../../../../tests/parity/model-load/empty-mesh.obj").as_bytes(),
        Expected::Empty,
        &["--logfile", "check.log"],
    );
}

fn compare(case: &str, filename: &str, bytes: &[u8], expected: Expected) {
    compare_with_flags(case, filename, bytes, expected, &[]);
}

fn compare_with_flags(
    case: &str,
    filename: &str,
    bytes: &[u8],
    expected: Expected,
    flags: &[&str],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("case.txt"), case).unwrap();
    preset_files(root, "Creality", "Creality Ender-3 0.4 nozzle");
    let native = run(
        Engine {
            root,
            name: "native",
            bin: runner.bin(),
        },
        (filename, bytes),
        expected,
        flags,
    );
    let ares = run(
        Engine {
            root,
            name: "ares",
            bin: Path::new(env!("CARGO_BIN_EXE_ares")),
        },
        (filename, bytes),
        expected,
        flags,
    );
    let path = log_path(flags);
    for engine in ["native", "ares"] {
        let actual = fs::read(root.join(engine).join(path)).ok();
        let expected_log = if log_suppressed(flags) {
            None
        } else {
            expected_log(expected, &resolved_input(root, engine, filename))
        };
        match &expected_log {
            Some(line) => assert_eq!(
                actual.as_deref(),
                Some(line.as_bytes()),
                "{engine}: {root:?}"
            ),
            None => assert_eq!(actual, None, "{engine}: {root:?}"),
        }
        if path != "00000.log" {
            assert_eq!(
                fs::read(root.join(engine).join("00000.log")).ok(),
                None,
                "{engine}: {root:?}"
            );
        }
    }
    if matches!(expected, Expected::Slice) {
        assert!(
            normalized_gcode(&ares.join("plate_1.gcode"))
                == normalized_gcode(&native.join("plate_1.gcode")),
            "whole G-code differs: {root:?}",
        );
    }
}

fn log_path<'a>(flags: &'a [&'a str]) -> &'a str {
    flags
        .windows(2)
        .find(|pair| pair[0] == "--logfile")
        .map_or("00000.log", |pair| pair[1])
}

fn log_suppressed(flags: &[&str]) -> bool {
    flags
        .windows(2)
        .any(|pair| pair[0] == "--debug" && pair[1] == "0")
}

fn resolved_input(root: &Path, engine: &str, filename: &str) -> PathBuf {
    let path = Path::new(filename);
    if path.is_absolute() {
        path.to_owned()
    } else {
        root.join(engine).join(path)
    }
}

fn expected_log(expected: Expected, input: &Path) -> Option<String> {
    let filename = input.display();
    Some(match expected {
        Expected::Slice => return None,
        Expected::ShortFace => format!(
            "load_obj: failed to parse {filename}. The file contains polygons with less than 2 vertices.\n"
        ),
        Expected::LongFace => format!(
            "load_obj: failed to parse {filename}. The file contains polygons with more than 4 vertices.\n"
        ),
        Expected::InvalidIndex => format!(
            "load_obj: failed to parse {filename}. The file contains invalid vertex index.\n"
        ),
        Expected::Empty => {
            format!("load_obj: This OBJ file couldn't be read because it's empty. {filename}\n")
        }
    })
}

struct Engine<'a> {
    root: &'a Path,
    name: &'a str,
    bin: &'a Path,
}

fn run(
    Engine {
        root,
        name: engine,
        bin,
    }: Engine<'_>,
    (filename, bytes): (&str, &[u8]),
    expected: Expected,
    flags: &[&str],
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
    let argv = [ARGS.as_slice(), flags, &[filename]].concat();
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
        _ => (250, -6, &["result.json"]),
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
