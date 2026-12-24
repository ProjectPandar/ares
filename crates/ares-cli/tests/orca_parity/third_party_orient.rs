#![cfg(target_os = "linux")]
//! Orientation report stdout and exported geometry for meshes with >59
//! quantized normals and many equal-area facets.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use crate::{
    artifacts,
    case_support::{
        cli_inventory as inventory, cli_run as run, direct_stl_slice::normalized_gcode,
    },
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const E3: &[u8] = include_bytes!("../../../../tests/parity/orca_cli_ender3.3mf");

fn fixture(prefix: &str) -> Option<(OrcaRunner, PathBuf)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    Some((runner, root))
}

fn write_3mf(path: &Path, vertices: &[[f64; 3]], triangles: &[[u32; 3]]) {
    let vertices: String = vertices
        .iter()
        .map(|[x, y, z]| format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>"))
        .collect();
    let triangles: String = triangles
        .iter()
        .map(|[a, b, c]| format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"))
        .collect();
    let model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><model unit=\"millimeter\" xml:lang=\"en-US\" \
         xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"><resources>\
         <object id=\"1\" name=\"m\"><mesh><vertices>{vertices}</vertices>\
         <triangles>{triangles}</triangles></mesh></object></resources>\
         <build><item objectid=\"1\"/></build></model>"
    );
    let members = [
        (
            "[Content_Types].xml",
            "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
             <Default ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\" Extension=\"model\"/>\
             <Default ContentType=\"application/vnd.openxmlformats-package.relationships+xml\" Extension=\"rels\"/></Types>",
        ),
        (
            "_rels/.rels",
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" \
             Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>",
        ),
        ("3D/3dmodel.model", model.as_str()),
    ];
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in members {
        archive
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        archive.write_all(content.as_bytes()).unwrap();
    }
    fs::write(path, archive.finish().unwrap().into_inner()).unwrap();
}

/// A jittered 7x9 ellipsoid: 108 facets with 108 distinct quantized normals,
/// exercising unordered_map rehashes at 59 and 127 buckets.
fn sphere_3mf(path: &Path) {
    let rings = 7;
    let segments = 9;
    let mut vertices = vec![[0.0, 0.0, 1.7]];
    for ring in 1..rings {
        let theta = std::f64::consts::PI * ring as f64 / rings as f64;
        for segment in 0..segments {
            let phi = 2.0 * std::f64::consts::PI * segment as f64 / segments as f64;
            let radius = 1.0
                + 0.07 * (3.0 * phi + 2.0 * theta).sin()
                + 0.03 * (5.0 * theta - 4.0 * phi).cos();
            vertices.push([
                radius * theta.sin() * phi.cos(),
                radius * theta.sin() * phi.sin(),
                1.3 * radius * theta.cos(),
            ]);
        }
    }
    vertices.push([0.0, 0.0, -1.7]);
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for segment in 0..segments {
        triangles.push([
            0,
            (1 + segment) as u32,
            (1 + (segment + 1) % segments) as u32,
        ]);
    }
    for ring in 0..rings - 2 {
        let a = 1 + ring * segments;
        let b = a + segments;
        for segment in 0..segments {
            let next = (segment + 1) % segments;
            triangles.push([
                (a + segment) as u32,
                (b + segment) as u32,
                (b + next) as u32,
            ]);
            triangles.push([(a + segment) as u32, (b + next) as u32, (a + next) as u32]);
        }
    }
    let last = 1 + (rings - 2) * segments;
    let south = vertices.len() - 1;
    for segment in 0..segments {
        triangles.push([
            (last + segment) as u32,
            south as u32,
            (last + (segment + 1) % segments) as u32,
        ]);
    }
    write_3mf(path, &vertices, &triangles);
}

/// A regular 24-side prism whose cap area equals every side area, so the
/// top 24 candidate groups have identical accumulated area and exercise the
/// unstable libstdc++ sort tie order.
fn prism24_3mf(path: &Path) {
    let sides = 24usize;
    let radius = 10.0_f64;
    let cap =
        0.5 * sides as f64 * radius * radius * (2.0 * std::f64::consts::PI / sides as f64).sin();
    let side_length = 2.0 * radius * (std::f64::consts::PI / sides as f64).sin();
    let height = cap / side_length;
    let mut vertices = Vec::new();
    for z in [0.0, height] {
        for index in 0..sides {
            let angle = 2.0 * std::f64::consts::PI * index as f64 / sides as f64;
            vertices.push([radius * angle.cos(), radius * angle.sin(), z]);
        }
    }
    let mut triangles = Vec::new();
    for index in 0..sides {
        let next = (index + 1) % sides;
        triangles.push([index as u32, next as u32, (sides + index) as u32]);
        triangles.push([next as u32, (sides + next) as u32, (sides + index) as u32]);
    }
    let top_center = vertices.len() as u32;
    vertices.push([0.0, 0.0, height]);
    let bottom_center = vertices.len() as u32;
    vertices.push([0.0, 0.0, 0.0]);
    for index in 0..sides {
        let next = (index + 1) % sides;
        triangles.push([top_center, index as u32, next as u32]);
        triangles.push([bottom_center, (sides + next) as u32, (sides + index) as u32]);
    }
    write_3mf(path, &vertices, &triangles);
}

fn zip_members(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut members = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        members.push((entry.name().to_owned(), bytes));
    }
    members.sort_by(|a, b| a.0.cmp(&b.0));
    members
}

fn compare_orientation_export(label: &str, write: impl FnOnce(&Path), extra: &[&str]) {
    let Some((runner, root)) = fixture(&format!("third-party-g-{label}-")) else {
        return;
    };
    let input = root.join("model.3mf");
    write(&input);
    let mut argv: Vec<OsString> = vec!["--orient".into(), "1".into()];
    argv.extend(extra.iter().map(OsString::from));
    argv.push(input.into_os_string());
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "{label} Native: {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{label} exit: {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "{label} stdout: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{label} stderr: {root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd/out")),
        inventory(&root.join("native/cwd/out")),
        "{label} inventory: {root:?}"
    );
    let report = if extra.contains(&"--slice") {
        "out/result.json"
    } else {
        "result.json"
    };
    let native_report = fs::read(root.join("native/cwd").join(report)).unwrap_or_default();
    let ares_report = fs::read(root.join("ares/cwd").join(report)).unwrap_or_default();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "{label} result: {root:?}"
    );
    if extra.contains(&"--export-3mf") {
        assert_eq!(
            zip_members(&root.join("ares/cwd/x.3mf")),
            zip_members(&root.join("native/cwd/x.3mf")),
            "{label} exported model: {root:?}"
        );
    }
    let native_gcode = root.join("native/cwd/out/plate_1.gcode");
    if native_gcode.exists() {
        assert_eq!(
            normalized_gcode(&root.join("ares/cwd/out/plate_1.gcode")),
            normalized_gcode(&native_gcode),
            "{label} G-code: {root:?}"
        );
    }
}

#[test]
fn third_party_g_saved_orientation_stdout_matches_native() {
    compare_orientation_export(
        "saved",
        |path| fs::write(path, E3).unwrap(),
        &["--slice", "0", "--outputdir", "out"],
    );
}

#[test]
fn third_party_g_many_directions_orientation_export_matches_native() {
    compare_orientation_export("many-directions", sphere_3mf, &["--export-3mf", "x.3mf"]);
}

#[test]
fn third_party_g_symmetric_prism_orientation_export_matches_native() {
    compare_orientation_export("prism24", prism24_3mf, &["--export-3mf", "x.3mf"]);
}

#[test]
fn third_party_g_orientation_stdout_survives_later_failure() {
    for (label, write) in [
        ("many-directions", sphere_3mf as fn(&Path)),
        ("prism24", prism24_3mf as fn(&Path)),
    ] {
        let Some((runner, root)) = fixture(&format!("third-party-g-fail-{label}-")) else {
            return;
        };
        let input = root.join("model.3mf");
        write(&input);
        let argv: Vec<OsString> = [
            "--orient",
            "1",
            "--slice",
            "0",
            "--outputdir",
            "out",
            input.to_str().unwrap(),
        ]
        .into_iter()
        .map(OsString::from)
        .collect();
        let native = run(runner.bin(), &root, "native", &argv);
        let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "{label}: {root:?}"
        );
        assert_eq!(ares.stdout, native.stdout, "{label} stdout: {root:?}");
        assert_eq!(ares.stderr, native.stderr, "{label} stderr: {root:?}");
    }
}
