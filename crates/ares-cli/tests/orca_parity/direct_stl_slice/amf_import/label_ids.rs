use std::{ffi::OsString, fmt::Write as _, fs, path::Path};

use super::super::normalized_gcode;
use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const BOX_VERTS: [[f32; 3]; 8] = [
    [0.0, 0.0, 0.0],
    [20.0, 0.0, 0.0],
    [20.0, 20.0, 0.0],
    [0.0, 20.0, 0.0],
    [0.0, 0.0, 10.0],
    [20.0, 0.0, 10.0],
    [20.0, 20.0, 10.0],
    [0.0, 20.0, 10.0],
];

const BOX_TRIS: [[usize; 3]; 12] = [
    [0, 2, 1],
    [0, 3, 2],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [2, 3, 7],
    [2, 7, 6],
    [0, 4, 7],
    [0, 7, 3],
    [1, 2, 6],
    [1, 6, 5],
];

fn amf_xml(materials: &[Option<&str>], constellation: &str) -> Vec<u8> {
    let mut xml =
        String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<amf unit=\"millimeter\">");
    for material in materials {
        match material {
            Some(id) => write!(
                xml,
                "<material id=\"{id}\"><metadata type=\"name\">Mat{id}</metadata></material>"
            )
            .unwrap(),
            None => xml.push_str("<material><metadata type=\"name\">Anon</metadata></material>"),
        }
    }
    xml.push_str("<object id=\"0\"><mesh><vertices>");
    for [x, y, z] in BOX_VERTS {
        write!(
            xml,
            "<vertex><coordinates><x>{x}</x><y>{y}</y><z>{z}</z></coordinates></vertex>"
        )
        .unwrap();
    }
    xml.push_str("</vertices><volume>");
    for [a, b, c] in BOX_TRIS {
        write!(
            xml,
            "<triangle><v1>{a}</v1><v2>{b}</v2><v3>{c}</v3></triangle>"
        )
        .unwrap();
    }
    xml.push_str("</volume></mesh></object>");
    xml.push_str(constellation);
    xml.push_str("</amf>\n");
    xml.into_bytes()
}

fn bbl_preset_args() -> [OsString; 4] {
    let src = repo_root().join("tests/parity/cli-explicit-machine-limits");
    [
        "--load-settings".into(),
        format!(
            "{};{}",
            src.join("machine.json").display(),
            src.join("process.json").display()
        )
        .into(),
        "--load-filaments".into(),
        src.join("filament.json").into_os_string(),
    ]
}

fn compare_bbl_amf(case: &str, files: &[(&str, Vec<u8>)], extra_inputs: &[&Path], extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("amf-label-ids-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mut argv: Vec<OsString> = vec![
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
    ];
    argv.extend(bbl_preset_args());
    argv.extend(extra.iter().map(OsString::from));
    for (name, bytes) in files {
        let path = root.join(name);
        fs::write(&path, bytes).unwrap();
        argv.push(path.into_os_string());
    }
    for path in extra_inputs {
        argv.push(path.as_os_str().to_owned());
    }
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native failed at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "result.json differs at {root:?}"
    );
    assert_eq!(
        normalized_gcode(&ares_cwd.join("out/plate_1.gcode")),
        normalized_gcode(&native_cwd.join("out/plate_1.gcode")),
        "G-code differs at {root:?}"
    );
}

#[test]
fn amf_single_and_duplicate_materials_match_native_label_ids() {
    compare_bbl_amf(
        "one-material",
        &[("one_mat.amf", amf_xml(&[Some("1")], ""))],
        &[],
        &[],
    );
    compare_bbl_amf(
        "dup-materials",
        &[(
            "dup_mat.amf",
            amf_xml(&[Some("1"), Some("2"), Some("1")], ""),
        )],
        &[],
        &[],
    );
}

#[test]
fn amf_constellation_three_instances_match_native_label_ids() {
    let constellation = concat!(
        "<constellation id=\"1\">",
        "<instance objectid=\"0\"><deltax>0</deltax><deltay>0</deltay><deltaz>0</deltaz></instance>",
        "<instance objectid=\"0\"><deltax>30</deltax><deltay>0</deltay><deltaz>0</deltaz></instance>",
        "<instance objectid=\"0\"><deltax>0</deltax><deltay>30</deltay><deltaz>0</deltaz></instance>",
        "</constellation>"
    );
    compare_bbl_amf(
        "constellation-3",
        &[("constel3.amf", amf_xml(&[], constellation))],
        &[],
        &[],
    );
}

#[test]
fn amf_material_and_printable_only_constellation_match_native_label_ids() {
    let constellation = concat!(
        "<constellation id=\"1\">",
        "<instance objectid=\"0\"><deltax>30</deltax></instance>",
        "<instance objectid=\"0\"><printable>1</printable></instance>",
        "</constellation>"
    );
    compare_bbl_amf(
        "anon-mat-constel",
        &[("anon_constel.amf", amf_xml(&[None], constellation))],
        &[],
        &["--arrange", "1"],
    );
}

#[test]
fn amf_with_materials_and_second_stl_input_matches_native_label_ids() {
    let constellation = concat!(
        "<constellation id=\"1\">",
        "<instance objectid=\"0\"><deltax>0</deltax><deltay>0</deltay><deltaz>0</deltaz></instance>",
        "<instance objectid=\"0\"><deltax>30</deltax><deltay>0</deltay><deltaz>0</deltaz></instance>",
        "</constellation>"
    );
    let cube = repo_root().join("tests/parity/cube10.stl");
    compare_bbl_amf(
        "multi-amf-stl",
        &[(
            "mat_constel.amf",
            amf_xml(&[Some("1"), Some("2")], constellation),
        )],
        &[cube.as_path()],
        &["--arrange", "1"],
    );
}
