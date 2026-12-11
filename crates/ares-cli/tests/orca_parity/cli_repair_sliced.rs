use std::{
    ffi::OsString,
    fs,
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::cli_no_check::{gcode, inventory, run};
use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const MODEL_MEMBER: &str = "3D/Objects/cube10.stl_1.model";

fn tracked_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity/orca_cli_ender3.3mf")
}

#[test]
fn cli_repair_sliced_route_control_matches_native() {
    compare(&["--slice", "1"], false);
}

#[test]
fn cli_repair_before_slice_matches_native() {
    compare(&["--repair", "--slice", "1"], false);
}

#[test]
fn cli_repair_after_slice_matches_native() {
    compare(&["--slice", "1", "--repair"], false);
}

#[test]
fn cli_repair_false_matches_native() {
    compare(&["--repair=false", "--slice", "1"], false);
}

#[test]
fn cli_repair_refuses_nonconvex_saved_volume() {
    compare(&["--repair", "--slice", "1"], true);
}

#[test]
fn cli_repair_direct_stl_with_stock_presets_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-direct-stl-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let profiles =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../OrcaSlicer/resources/profiles");
    let machine = profiles.join("Snapmaker/machine/Snapmaker U1 (0.4 nozzle).json");
    let process = profiles.join("Snapmaker/process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json");
    let filament = profiles.join("Snapmaker/filament/Generic PETG @U1 0.4 nozzle.json");
    let mut argv: Vec<OsString> = [
        "--debug".into(),
        "0".into(),
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.into_os_string(),
        "--repair".into(),
        "--arrange".into(),
        "1".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
    ]
    .to_vec();
    argv.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/parity/cube10.stl")
            .into_os_string(),
    );
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    assert!(
        !gcode(&native_cwd).is_empty() && gcode(&ares_cwd) == gcode(&native_cwd),
        "G-code differs: {root:?}"
    );
}

fn compare(slice_args: &[&str], refusal: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-sliced-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = if refusal {
        let path = root.join("nonconvex.3mf");
        fs::write(&path, nonconvex_fixture(&tracked_fixture())).unwrap();
        path
    } else {
        tracked_fixture()
    };
    let mut argv: Vec<OsString> = ["--debug", "0"]
        .into_iter()
        .chain(slice_args.iter().copied())
        .chain(["--outputdir", "out"])
        .map(OsString::from)
        .collect();
    argv.push(fixture.into_os_string());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert!(native_cwd.join("out/plate_1.gcode").exists(), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    if refusal {
        assert_eq!(ares.status.code(), Some(1), "{root:?}");
        let stderr = String::from_utf8_lossy(&ares.stderr);
        assert!(stderr.contains("outward convex"), "{stderr} at {root:?}");
        assert!(
            !inventory(&ares_cwd)
                .iter()
                .any(|path| path == "out/plate_1.gcode"),
            "{root:?}"
        );
        return;
    }
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let actual = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&actual) == result_comparison_bytes(&native_report),
        "complete report differs: {root:?}"
    );
    assert!(
        gcode(&ares_cwd) == gcode(&native_cwd),
        "G-code differs: {root:?}"
    );
}

/// The tracked cube fixture with its object mesh replaced by a closed,
/// consistently wound but non-convex L-prism. Every other archive member
/// (settings, plate data, relationships) is byte-identical to the fixture.
fn nonconvex_fixture(source: &Path) -> Vec<u8> {
    let mut archive_in = ZipArchive::new(Cursor::new(fs::read(source).unwrap())).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for index in 0..archive_in.len() {
        let mut entry = archive_in.by_index(index).unwrap();
        out.start_file(entry.name(), options).unwrap();
        if entry.name() == MODEL_MEMBER {
            let xml = String::from_utf8({
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).unwrap();
                bytes
            })
            .unwrap();
            out.write_all(replace_mesh(&xml).as_bytes()).unwrap();
        } else {
            io::copy(&mut entry, &mut out).unwrap();
        }
    }
    out.finish().unwrap().into_inner()
}

fn replace_mesh(xml: &str) -> String {
    let (vertices, triangles) = l_prism();
    let vertices = vertices
        .iter()
        .map(|[x, y, z]| format!("     <vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>\n"))
        .collect::<String>();
    let triangles = triangles
        .iter()
        .map(|[a, b, c]| format!("     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>\n"))
        .collect::<String>();
    fn splice(xml: &str, tag: &str, body: &str) -> String {
        let open = xml.find(&format!("<{tag}>")).unwrap() + tag.len() + 2;
        let close = xml.find(&format!("</{tag}>")).unwrap();
        format!(
            "{before}{body}{after}",
            before = &xml[..open],
            after = &xml[close..]
        )
    }
    splice(&splice(xml, "vertices", &vertices), "triangles", &triangles)
}

/// Closed L-prism: the hexagon (-5,-5) (5,-5) (5,0) (0,0) (0,5) (-5,5)
/// extruded from z=-5 to z=5, wound outward.
fn l_prism() -> (Vec<[i32; 3]>, Vec<[usize; 3]>) {
    let polygon = [(-5, -5), (5, -5), (5, 0), (0, 0), (0, 5), (-5, 5)];
    let mut vertices = Vec::new();
    for z in [-5, 5] {
        vertices.extend(polygon.iter().map(|&(x, y)| [x, y, z]));
    }
    let mut triangles = Vec::new();
    for i in 1..5 {
        triangles.push([0, i + 1, i]);
        triangles.push([6, 6 + i, 6 + i + 1]);
    }
    for i in 0..6 {
        let j = (i + 1) % 6;
        triangles.push([i, j, j + 6]);
        triangles.push([i, j + 6, i + 6]);
    }
    (vertices, triangles)
}
