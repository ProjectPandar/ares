use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::{OrcaRunner, compare_ordered_bytes_generator_only};
use crate::{
    artifacts,
    case_support::{cli_no_check::run, export_3mf_sliced_rejection::rewrite_project},
    native_environment,
    runner::repo_root,
};

#[test]
fn forced_arrangement_moves_the_selected_saved_plate_instance() {
    compare("forced", Some("1"), "135.5,136");
}

#[test]
fn omitted_arrangement_preserves_the_selected_saved_plate_instance() {
    compare("omitted", None, "66,66");
}

#[test]
fn disabled_arrangement_preserves_the_selected_saved_plate_instance() {
    compare("disabled", Some("0"), "66,66");
}

fn compare(tag: &str, arrange: Option<&str>, native_center: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved plate arrangement Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("saved-plate-arrange-{tag}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    stage(runner.bin(), &root);
    let argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .chain(arrange.into_iter().flat_map(|value| ["--arrange", value]))
        .map(OsString::from)
        .chain([root.join("saved.3mf").into_os_string()])
        .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = slice(runner.bin(), &root, "native", &argv);
    assert_eq!(object_center(&native), native_center, "Native at {root:?}");
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
}

pub(super) fn slice(bin: &Path, root: &Path, engine: &str, argv: &[OsString]) -> Vec<u8> {
    let output = run(bin, root, engine, argv);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{engine} at {root:?}: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    let out = root.join(engine).join("cwd/out");
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{engine} result at {out:?}");
    assert_eq!(report["plate_index"], 1, "{engine} plate at {out:?}");
    fs::read(out.join("plate_1.gcode")).unwrap()
}

fn object_center(gcode: &[u8]) -> &str {
    std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .find(|line| line.starts_with("EXCLUDE_OBJECT_DEFINE NAME=notched-90.stl_"))
        .and_then(|line| line.split_once(" CENTER="))
        .and_then(|(_, coords)| coords.split_ascii_whitespace().next())
        .expect("saved prism center in G-code")
}

pub(super) fn stage(native: &Path, root: &Path) {
    let prism = root.join("notched-90.stl");
    fs::write(&prism, prism_stl()).unwrap();
    let vendor = repo_root().join("OrcaSlicer/resources/profiles/Snapmaker");
    let machine = vendor.join("machine/Snapmaker U1 (0.4 nozzle).json");
    let process = vendor.join("process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json");
    let filament = vendor.join("filament/Generic PETG @U1 0.4 nozzle.json");
    let argv = [
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.into_os_string(),
        "--export-3mf".into(),
        "source.3mf".into(),
        prism.into_os_string(),
    ];
    fs::write(
        root.join("source-argv.json"),
        serde_json::to_vec(&argv).unwrap(),
    )
    .unwrap();
    let output = run(native, root, "source", &argv);
    assert_eq!(
        output.status.code(),
        Some(0),
        "Native source export at {root:?}: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    let archive = fs::read(root.join("source/cwd/source.3mf")).unwrap();
    // Keep the saved plate record from an arranged export but restore the mesh's off-center pose.
    let saved = rewrite_project(&archive, |name, xml| {
        if name != "3D/3dmodel.model" {
            return xml.to_owned();
        }
        let item = xml.lines().find(|line| line.contains("<item ")).unwrap();
        let (_, attr) = item.split_once("transform=\"").unwrap();
        let (matrix, _) = attr.split_once('"').unwrap();
        let linear = "1 0 0 0 1 0 0 0 1 ";
        assert_ne!(matrix.strip_prefix(linear).unwrap(), "0 0 0");
        xml.replacen(item, &item.replace(matrix, "1 0 0 0 1 0 0 0 1 0 0 0"), 1)
    });
    fs::write(root.join("saved.3mf"), saved).unwrap();
}

fn prism_stl() -> Vec<u8> {
    let vertices = [
        [80.0_f32, 60.0, 0.0],
        [72.0, 72.0, 0.0],
        [80.0, 72.0, 0.0],
        [72.0, 66.0, 0.0],
        [52.0, 60.0, 0.0],
        [52.0, 66.0, 0.0],
        [80.0, 60.0, 2.0],
        [80.0, 72.0, 2.0],
        [72.0, 72.0, 2.0],
        [72.0, 66.0, 2.0],
        [52.0, 60.0, 2.0],
        [52.0, 66.0, 2.0],
    ];
    let faces = [
        [0, 1, 2],
        [0, 3, 1],
        [0, 4, 3],
        [3, 4, 5],
        [6, 7, 8],
        [6, 8, 9],
        [6, 9, 10],
        [9, 11, 10],
        [0, 2, 7],
        [0, 7, 6],
        [2, 1, 8],
        [2, 8, 7],
        [1, 3, 9],
        [1, 9, 8],
        [3, 5, 11],
        [3, 11, 9],
        [5, 4, 10],
        [5, 10, 11],
        [4, 0, 6],
        [4, 6, 10],
    ];
    let mut bytes = vec![0; 80];
    bytes.extend(20_u32.to_le_bytes());
    for face in faces {
        bytes.extend([0; 12]);
        for index in face {
            for coordinate in vertices[index] {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0; 2]);
    }
    bytes
}
