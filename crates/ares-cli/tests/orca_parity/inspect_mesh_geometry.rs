#![cfg(target_os = "linux")]

use std::{
    fmt::Write as _,
    fs,
    io::{Cursor, Read, Write},
    path::PathBuf,
    process::Command,
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const STOCK: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-jerk-tail-precision/stock-control.3mf");
const PLAIN: &[u8] = include_bytes!("../../../../tests/parity/export-stl-plain-raw/plain.3mf");

fn rewrite_zip(input: &[u8], mut edit: impl FnMut(&str, Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().to_owned();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        let bytes = edit(&name, bytes);
        output
            .start_file(&name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn matrix_transform() -> String {
    let (ax, ay, az) = (30f64.to_radians(), 20f64.to_radians(), 10f64.to_radians());
    let rx = [
        [1., 0., 0.],
        [0., ax.cos(), -ax.sin()],
        [0., ax.sin(), ax.cos()],
    ];
    let ry = [
        [ay.cos(), 0., ay.sin()],
        [0., 1., 0.],
        [-ay.sin(), 0., ay.cos()],
    ];
    let rz = [
        [az.cos(), -az.sin(), 0.],
        [az.sin(), az.cos(), 0.],
        [0., 0., 1.],
    ];
    let mul = |a: [[f64; 3]; 3], b: [[f64; 3]; 3]| {
        std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
    };
    let m = mul(mul(rz, ry), rx);
    let scale = [1.2, 0.8, 1.5];
    let mut out = String::new();
    for column in 0..3 {
        for row in &m {
            write!(out, "{} ", row[column] * scale[column]).unwrap();
        }
    }
    out.push_str("0 0 0");
    out
}

fn prism_3mf() -> Vec<u8> {
    const SIDES: usize = 8;
    let mut vertices = Vec::new();
    for z in [0.0f64, 8.0] {
        for index in 0..SIDES {
            let angle = std::f64::consts::TAU * index as f64 / SIDES as f64;
            vertices.push([10.0 * angle.cos(), 10.0 * angle.sin(), z]);
        }
    }
    for index in 0..SIDES {
        let angle = std::f64::consts::TAU * index as f64 / SIDES as f64;
        let radius = 9.7;
        vertices.push([radius * angle.cos(), radius * angle.sin(), 8.5]);
    }
    let mut triangles = Vec::new();
    for index in 0..SIDES {
        let next = (index + 1) % SIDES;
        let (bottom, side, top) = (index, SIDES + index, 2 * SIDES + index);
        let (bottom_next, side_next, top_next) = (next, SIDES + next, 2 * SIDES + next);
        triangles.push([0, next, index]);
        triangles.push([bottom, side, side_next]);
        triangles.push([bottom, side_next, bottom_next]);
        triangles.push([side, side_next, top_next]);
        triangles.push([side, top_next, top]);
        triangles.push([SIDES * 2, top_next, top]);
    }
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" name="prism"><mesh><vertices>"#,
    );
    for [x, y, z] in vertices {
        write!(xml, r#"<vertex x="{x}" y="{y}" z="{z}"/>"#).unwrap();
    }
    xml.push_str("</vertices><triangles>");
    for [v1, v2, v3] in triangles {
        write!(xml, r#"<triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#).unwrap();
    }
    xml.push_str(
        "</triangles></mesh></object></resources><build><item objectid=\"1\"/></build></model>",
    );
    rewrite_zip(PLAIN, |name, bytes| {
        if name == "3D/3dmodel.model" {
            xml.as_bytes().to_vec()
        } else {
            bytes
        }
    })
}

fn rotated_part() -> Vec<u8> {
    let transform = matrix_transform();
    rewrite_zip(STOCK, |name, mut bytes| {
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes).unwrap();
            let identity = r#"transform="1 0 0 0 1 0 0 0 1 0 0 0""#;
            bytes = text
                .replace(identity, &format!(r#"transform="{transform}""#))
                .into_bytes();
        }
        bytes
    })
}

fn two_parts() -> Vec<u8> {
    let transform = matrix_transform();
    rewrite_zip(STOCK, |name, mut bytes| {
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes).unwrap();
            let component = r#"<component p:path="/3D/Objects/cube0.stl_1.model" objectid="1" p:UUID="00010000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>"#;
            let second = format!(
                r#"<component p:path="/3D/Objects/cube0.stl_1.model" objectid="1" p:UUID="00010000-b206-40ff-9872-83e8017abed2" transform="{transform}"/>"#
            );
            bytes = text
                .replace(component, &format!("{component}\n   {second}"))
                .into_bytes();
        } else if name == "Metadata/model_settings.config" {
            let text = String::from_utf8(bytes).unwrap();
            let start = text.find("    <part id=\"1\"").unwrap();
            let end = text[start..].find("</part>").unwrap() + start + "</part>".len();
            let part = &text[start..end];
            let second = part
                .replace("id=\"1\"", "id=\"2\"")
                .replace("cube0.stl", "cube0.stl rotated");
            bytes = text
                .replacen(part, &format!("{part}\n{second}"), 1)
                .into_bytes();
        }
        bytes
    })
}

fn compare(runner: &OrcaRunner, name: &str, bytes: &[u8]) -> bool {
    let root: tempfile::TempDir = tempfile::Builder::new()
        .prefix(&format!("inspect-geometry-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let input = root.path().join("input.3mf");
    fs::write(&input, bytes).unwrap();
    let mut outcomes = Vec::new();
    for (engine, bin) in [
        ("native", runner.bin().to_path_buf()),
        ("ares", PathBuf::from(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let work = root.path().join(engine);
        let cwd = work.join("cwd");
        let tmp = work.join("tmp");
        fs::create_dir_all(&cwd).unwrap();
        fs::create_dir_all(&tmp).unwrap();
        let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&cwd)
                .env("TMPDIR", tmp)
                .env("ORCA_250_JOB_APPDIR", &appdir)
                .env("ORCA_JOB_APPDIR", &appdir)
                .args(["--inspect-mesh", input.to_str().unwrap()]),
        );
        let result = fs::read(cwd.join("result.json"))
            .ok()
            .map(|data| result_comparison_bytes(&data).to_vec());
        outcomes.push((output.status.code(), output.stdout, output.stderr, result));
    }
    assert_eq!(outcomes[1].0, outcomes[0].0, "{name}");
    assert_eq!(outcomes[1].1, outcomes[0].1, "{name} stdout");
    assert_eq!(outcomes[1].2, outcomes[0].2, "{name} stderr");
    assert_eq!(outcomes[1].3, outcomes[0].3, "{name} result");
    true
}

#[test]
fn inspect_mesh_rotated_scaled_part_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let bytes = rotated_part();
    assert!(compare(&runner, "rotated", &bytes));
}

#[test]
fn inspect_mesh_prism_chamfers_and_discarded_planes_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let bytes = prism_3mf();
    assert!(compare(&runner, "prism", &bytes));
}

#[test]
fn inspect_mesh_two_parts_one_rotated_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let bytes = two_parts();
    assert!(compare(&runner, "two-parts", &bytes));
}
