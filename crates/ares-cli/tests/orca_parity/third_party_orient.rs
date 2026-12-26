#![cfg(target_os = "linux")]
//! `--orient 1` prints the tested orientations of every object once, as soon
//! as the model is loaded (`Orient.cpp:153-203`, `OrcaSlicer.cpp:5270-5285`).

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Write},
    path::Path,
};

use super::files::fixture;
use crate::{
    case_support::{
        cli_inventory as inventory, cli_run as run,
        direct_stl_slice::normalized_gcode,
        export_3mf::{archive_members, compare_archive_members},
    },
    load_settings_cli::preset_files,
    native_wall_clock::result_comparison_bytes,
};

const E3: &[u8] = include_bytes!("../../../../tests/parity/orca_cli_ender3.3mf");
const PRISM: &[u8] = include_bytes!("../../../../tests/parity/unequal-end-prism.stl");
const CUBE: &[u8] = include_bytes!("../../../../tests/parity/stock-rectilinear/cube20.stl");
const OVERHANG: &[u8] = include_bytes!("../../../../tests/parity/overhang.stl");
const ENDER: Option<(&str, &str)> = Some(("Creality", "Creality Ender-3 0.4 nozzle"));
/// Its tree supports print a warning for every slice.
const COLIDO: Option<(&str, &str)> = Some(("CoLiDo", "CoLiDo DIY 4.0 V2 0.4 nozzle"));

fn mesh_3mf(vertices: &[[f64; 3]], triangles: &[[u32; 3]]) -> Vec<u8> {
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
    archive.finish().unwrap().into_inner()
}

/// A jittered 7x9 ellipsoid: 108 facets with 108 distinct quantized normals,
/// exercising unordered_map rehashes at 59 and 127 buckets.
fn sphere_3mf() -> Vec<u8> {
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
    mesh_3mf(&vertices, &triangles)
}

/// A regular 24-side prism whose cap area equals every side area, so the
/// top 24 candidate groups have identical accumulated area and exercise the
/// unstable libstdc++ sort tie order.
fn prism24_3mf() -> Vec<u8> {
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
    mesh_3mf(&vertices, &triangles)
}

/// Runs both CLIs with `--orient 1` and compares exit code, streams and every
/// written file. Returns the common stdout.
fn compare(
    label: &str,
    presets: Option<(&str, &str)>,
    args: &[&str],
    inputs: &[(&str, &[u8])],
) -> String {
    let Some((runner, root)) = fixture(&format!("third-party-g-{label}-")) else {
        return String::new();
    };
    let mut argv: Vec<OsString> = ["--orient", "1", "--outputdir", "out"]
        .iter()
        .chain(args)
        .map(OsString::from)
        .collect();
    if let Some((vendor, printer)) = presets {
        let files = preset_files(&root, vendor, printer);
        argv.extend([
            "--load-settings".into(),
            format!("{};{}", files[0], files[1]).into(),
            "--load-filaments".into(),
            files[2].clone().into(),
        ]);
    }
    for (name, bytes) in inputs {
        let input = root.join(name);
        fs::write(&input, bytes).unwrap();
        argv.push(input.into_os_string());
    }
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status, native.status, "exit: {root:?}");
    let stdout = String::from_utf8(native.stdout).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&ares.stdout),
        stdout,
        "stdout: {root:?}"
    );
    assert_eq!(ares.stderr, native.stderr, "stderr: {root:?}");
    // The log file has its own tests (`cli_debug_logfile`).
    let [files, ares_files] = ["native", "ares"].map(|side| {
        let mut files = inventory(&root.join(side).join("cwd"));
        files.retain(|file| file != "00000.log");
        files
    });
    assert_eq!(ares_files, files, "files: {root:?}");
    for file in files.iter().filter(|file| !file.ends_with('/')) {
        let [native, ares] = ["native", "ares"].map(|side| root.join(side).join("cwd").join(file));
        if file.ends_with(".3mf") {
            eprintln!("comparing the packages at {root:?}");
            compare_archive_members(&archive_members(&native), &archive_members(&ares), &ares);
        } else if file.ends_with(".gcode") {
            assert_eq!(
                normalized_gcode(&ares),
                normalized_gcode(&native),
                "{file}: {root:?}"
            );
        } else if file.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(&fs::read(ares).unwrap()),
                result_comparison_bytes(&fs::read(native).unwrap()),
                "{file}: {root:?}"
            );
        } else {
            assert!(
                fs::read(ares).unwrap() == fs::read(native).unwrap(),
                "{file}: {root:?}"
            );
        }
    }
    stdout
}

#[test]
fn third_party_g_saved_slice_prints_orientation() {
    let slice = ["--slice", "0"];
    compare("saved", None, &slice, &[("model.3mf", E3)]);
}

#[test]
fn third_party_g_orientation_choice_matches_native() {
    let export = ["--export-3mf", "x.3mf"];
    let sphere = sphere_3mf();
    compare("sphere", None, &export, &[("model.3mf", &sphere)]);
    let prism = prism24_3mf();
    compare("prism24", None, &export, &[("model.3mf", &prism)]);
}

/// The models leave the plate, so the slice fails after the orientation.
#[test]
fn third_party_g_failed_slice_prints_orientation() {
    let slice = ["--slice", "0"];
    let sphere = sphere_3mf();
    compare("sphere-fail", None, &slice, &[("model.3mf", &sphere)]);
    let prism = prism24_3mf();
    compare("prism24-fail", None, &slice, &[("model.3mf", &prism)]);
}

#[test]
fn third_party_g_orientation_precedes_support_messages() {
    let slice = ["--slice", "0"];
    let stdout = compare("tree", COLIDO, &slice, &[("model.stl", OVERHANG)]);
    if !stdout.is_empty() {
        let best = stdout.find("\nbest:").unwrap();
        assert!(best < stdout.find("Error: Not precalculated").unwrap());
    }
}

#[test]
fn third_party_g_stl_export_prints_orientation() {
    let prism = prism24_3mf();
    for (label, input) in [
        ("3mf", ("model.3mf", prism.as_slice())),
        ("saved", ("model.3mf", E3)),
        ("stl", ("model.stl", PRISM)),
    ] {
        compare(&format!("{label}-stl"), None, &["--export-stl"], &[input]);
        let stls = ["--export-stls", "parts"];
        compare(&format!("{label}-stls"), None, &stls, &[input]);
        let raw = ["--arrange", "0", "--export-stl"];
        compare(&format!("{label}-stl-raw"), None, &raw, &[input]);
    }
}

#[test]
fn third_party_g_single_stl_prints_orientation() {
    let input = [("model.stl", PRISM)];
    compare("stl-3mf", None, &["--export-3mf", "x.3mf"], &input);
    compare("stl-slice", ENDER, &["--slice", "0"], &input);
    let raw = ["--slice", "0", "--arrange", "0"];
    compare("stl-slice-raw", ENDER, &raw, &input);
}

#[test]
fn third_party_g_two_stls_print_orientation() {
    let inputs = [("a.stl", PRISM), ("b.stl", CUBE)];
    compare("stls-slice", ENDER, &["--slice", "0"], &inputs);
    compare("stls-stl", None, &["--export-stl"], &inputs);
    compare("stls-3mf", ENDER, &["--export-3mf", "x.3mf"], &inputs);
}

#[test]
fn third_party_g_failed_load_prints_no_orientation() {
    let inputs = [("a.stl", PRISM), ("b.stl", &CUBE[..300])];
    for (label, presets, args) in [
        ("slice", ENDER, ["--slice", "0"].as_slice()),
        ("stl", None, &["--export-stl"]),
        ("3mf", ENDER, &["--export-3mf", "x.3mf"]),
    ] {
        let stdout = compare(&format!("broken-{label}"), presets, args, &inputs);
        assert!(!stdout.contains("orientation"), "{label}");
    }
}

#[test]
fn third_party_g_info_shows_the_oriented_model() {
    let inputs = [("a.stl", PRISM), ("b.stl", CUBE)];
    compare("info-stl", None, &["--info", "--export-stl"], &inputs);
    compare("info-slice", ENDER, &["--info", "--slice", "0"], &inputs);
    compare("slice-info", ENDER, &["--slice", "0", "--info"], &inputs);
    let export = ["--info", "--export-stl"];
    compare("info-3mf", None, &export, &[("model.3mf", E3)]);
}

#[test]
fn third_party_g_standalone_info_prints_orientation_and_info() {
    let stl = compare("info-only-stl", ENDER, &["--info"], &[("model.stl", PRISM)]);
    let project = compare("info-only-3mf", None, &["--info"], &[("model.3mf", E3)]);
    for stdout in [stl, project] {
        if !stdout.is_empty() {
            assert!(stdout.contains("\nbest:"));
            assert!(stdout.contains("size_x"));
        }
    }
}

#[test]
fn third_party_g_settings_export_prints_orientation() {
    let slice = ["--export-settings", "s.json", "--slice", "0"];
    compare("set-slice", ENDER, &slice, &[("model.stl", PRISM)]);
}

/// Without presets Native orients, then rejects the default settings.
#[test]
fn third_party_g_default_settings_slice_prints_orientation() {
    for (label, args) in [
        ("default", ["--slice", "0"].as_slice()),
        ("default-raw", &["--slice", "0", "--arrange", "0"]),
    ] {
        compare(label, None, args, &[("model.stl", PRISM)]);
    }
}
