use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::super::{
    Mesh, box_mesh, mesh_fixture, meshes::read_mesh, resaved_by_native, stock_presets,
};
use super::open_top_cube;
use crate::{OrcaRunner, artifacts, case_support::cli_no_check::run};

#[test]
fn plain_3mf_export_with_repair_removes_duplicate_face_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempdir("plain-export-repair-");
    let input = root.join("plain.3mf");
    fs::write(&input, plain_fixture(cube_with_duplicate_face())).unwrap();
    let native = run_export(runner.bin(), &root, "native", &input, &["--repair"]);
    let expected = read_mesh(&native);
    assert_eq!(expected.1.len(), 12, "{root:?}");
    let ares = run_export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &input,
        &["--repair"],
    );
    assert_eq!(read_mesh(&ares), expected, "{root:?}");
}

#[test]
fn saved_sliced_export_with_repair_removes_duplicate_face_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempdir("saved-sliced-export-repair-");
    let fixture = root.join("cube.3mf");
    fs::write(&fixture, mesh_fixture(cube_with_duplicate_face())).unwrap();
    let input = resaved_by_native(&runner, &root, &fixture);
    let native = run_export(
        runner.bin(),
        &root,
        "native",
        &input,
        &["--repair", "--slice", "1"],
    );
    let expected = read_mesh(&native);
    assert_eq!(expected.1.len(), 12, "{root:?}");
    let ares = run_export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &input,
        &["--repair", "--slice", "1"],
    );
    assert_eq!(read_mesh(&ares), expected, "{root:?}");
}

#[test]
fn stl_export_with_repair_fills_open_top_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempdir("stl-export-repair-");
    let input = root.join("open-top.stl");
    fs::write(&input, binary_stl(open_top_cube())).unwrap();
    let native = run_export(runner.bin(), &root, "native", &input, &["--repair"]);
    let expected = read_mesh(&native);
    assert_eq!(expected.1.len(), 12, "{root:?}");
    let ares = run_export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &input,
        &["--repair"],
    );
    assert_eq!(read_mesh(&ares), expected, "{root:?}");
}

#[test]
fn plain_sliced_export_with_repair_removes_duplicate_face_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempdir("plain-sliced-export-repair-");
    let input = root.join("plain.3mf");
    fs::write(&input, plain_fixture(cube_with_duplicate_face())).unwrap();
    let native = plain_sliced_export(&root, runner.bin(), "native", &input, true);
    let expected = read_mesh(&native);
    assert_eq!(expected.1.len(), 12, "{root:?}");
    let ares = plain_sliced_export(
        &root,
        Path::new(env!("CARGO_BIN_EXE_ares")),
        "ares",
        &input,
        true,
    );
    assert_eq!(read_mesh(&ares), expected, "{root:?}");
}

#[test]
fn plain_3mf_repair_refusal_does_not_export_unrepaired_mesh() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let root = tempdir("plain-export-refusal-");
    let input = root.join("plain.3mf");
    fs::write(&input, plain_paint_conflict_fixture()).unwrap();
    let out = root.join("ares.3mf");
    let argv: Vec<OsString> = [
        OsString::from("--debug"),
        OsString::from("0"),
        OsString::from("--repair"),
        OsString::from("--export-3mf"),
        out.clone().into_os_string(),
        input.into_os_string(),
    ]
    .to_vec();
    let result = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert!(!result.status.success(), "{root:?}");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("mesh repair cannot remap facet paint state of a modified volume"),
        "{stderr} at {root:?}"
    );
    assert!(!out.exists(), "{root:?}");
}

fn tempdir(prefix: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn run_export(bin: &Path, root: &Path, label: &str, input: &Path, extra: &[&str]) -> PathBuf {
    let out = root.join(format!("{label}.3mf"));
    let mut argv: Vec<OsString> = ["--debug", "0"]
        .into_iter()
        .chain(extra.iter().copied())
        .map(OsString::from)
        .collect();
    argv.extend([
        "--export-3mf".into(),
        out.clone().into_os_string(),
        input.as_os_str().to_owned(),
    ]);
    let result = run(bin, root, label, &argv);
    assert_eq!(
        result.status.code(),
        Some(0),
        "{} at {root:?}",
        String::from_utf8_lossy(&result.stderr)
    );
    out
}

fn plain_sliced_export(
    root: &Path,
    bin: &Path,
    label: &str,
    input: &Path,
    repair: bool,
) -> PathBuf {
    let mut argv: Vec<OsString> = [
        "--debug",
        "0",
        "--orient",
        "0",
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--export-3mf",
        "archive.3mf",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    argv.extend(stock_presets());
    if repair {
        argv.push("--repair".into());
    }
    argv.push(input.as_os_str().to_owned());
    let result = run(bin, root, label, &argv);
    assert_eq!(
        result.status.code(),
        Some(0),
        "{} at {root:?}",
        String::from_utf8_lossy(&result.stderr)
    );
    root.join(label).join("cwd/out/archive.3mf")
}

fn cube_with_duplicate_face() -> Mesh {
    let (mut vertices, mut triangles) = box_mesh([-5.0; 3], [5.0; 3]);
    vertices.swap(1, 2);
    for index in triangles.iter_mut().flatten() {
        *index = match *index {
            1 => 2,
            2 => 1,
            other => other,
        };
    }
    let first = triangles[0];
    triangles.push(first);
    (vertices, triangles)
}

fn plain_paint_conflict_fixture() -> Vec<u8> {
    let (vertices, triangles) = box_mesh([-5.0; 3], [5.0; 3]);
    let mut triangles_xml = triangles
        .iter()
        .enumerate()
        .map(|(index, [a, b, c])| {
            let paint = if index == 0 { " paint_seam=\"8\"" } else { "" };
            format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"{paint}/>")
        })
        .collect::<String>();
    let [a, b, c] = triangles[0];
    triangles_xml.push_str(&format!(
        "<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\" paint_seam=\"4\"/>"
    ));
    plain_archive(&vertices, &triangles_xml)
}

fn plain_fixture((vertices, triangles): Mesh) -> Vec<u8> {
    let triangles = triangles
        .iter()
        .map(|[a, b, c]| format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"))
        .collect::<String>();
    plain_archive(&vertices, &triangles)
}

fn plain_archive(vertices: &[[f32; 3]], triangles: &str) -> Vec<u8> {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/export-stl-plain-raw/plain.3mf");
    let mut archive_in = ZipArchive::new(Cursor::new(fs::read(base).unwrap())).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    let vertices = vertices
        .iter()
        .map(|[x, y, z]| format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>"))
        .collect::<String>();
    for index in 0..archive_in.len() {
        let mut entry = archive_in.by_index(index).unwrap();
        out.start_file(entry.name(), options).unwrap();
        if entry.name() == "3D/3dmodel.model" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let xml = splice(&splice(&xml, "vertices", &vertices), "triangles", triangles);
            out.write_all(xml.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut out).unwrap();
        }
    }
    out.finish().unwrap().into_inner()
}

fn splice(xml: &str, tag: &str, body: &str) -> String {
    let open = xml.find(&format!("<{tag}>")).unwrap() + tag.len() + 2;
    let close = xml.find(&format!("</{tag}>")).unwrap();
    format!("{}{body}{}", &xml[..open], &xml[close..])
}

fn binary_stl((vertices, triangles): Mesh) -> Vec<u8> {
    let mut bytes = vec![0u8; 80];
    bytes.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for [a, b, c] in triangles {
        let [p, q, r] = [vertices[a], vertices[b], vertices[c]];
        let u = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let v = [r[0] - p[0], r[1] - p[1], r[2] - p[2]];
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        let normal = if length > 0.0 {
            normal.map(|value| value / length)
        } else {
            normal
        };
        for value in normal {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for point in [p, q, r] {
            for coordinate in point {
                bytes.extend_from_slice(&coordinate.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&[0u8; 2]);
    }
    bytes
}
