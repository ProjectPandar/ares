use std::{ffi::OsString, fs, path::Path};

use crate::{
    artifacts,
    case_support::{
        cli_no_check::run,
        direct_stl_slice::{inventory, normalized_gcode, normalized_report},
    },
    runner::{OrcaRunner, repo_root},
};

#[test]
fn cli_drops_plate_when_part_overlaps_the_unblocked_corner() {
    compare_stock_x1c(230.0, 17, 16);
}

#[test]
fn cli_prints_all_sixteen_plates_with_corner_exclusions() {
    compare_stock_x1c(230.0, 16, 16);
}

#[test]
fn cli_prints_seventeenth_plate_when_part_clears_the_corner() {
    compare_stock_x1c(210.0, 17, 17);
}

fn compare_stock_x1c(edge: f32, objects: usize, plates: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("arrange-x1c-{objects}x{edge}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let vendor = repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let machine = vendor.join("machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let process = vendor.join("process/0.20mm Standard @BBL X1C.json");
    let filament = vendor.join("filament/Bambu PLA Basic @BBL X1C.json");
    let settings = format!("{};{}", machine.display(), process.display());
    let mut argv = [
        "--arrange",
        "1",
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
    ]
    .map(OsString::from)
    .to_vec();
    argv.push(filament.into_os_string());
    let mut native_argv = argv.clone();
    native_argv
        .extend(["--allow-rotations=0", "--avoid-extrusion-cali-region=0"].map(OsString::from));
    let mesh = thin_cuboid(edge);
    for id in 1..=objects {
        let path = root.join(format!("part-{id:02}.stl"));
        fs::write(&path, mesh).unwrap();
        native_argv.push(path.as_os_str().to_owned());
        argv.push(path.into_os_string());
    }
    fs::write(
        root.join("native-argv.json"),
        serde_json::to_vec(&native_argv).unwrap(),
    )
    .unwrap();
    fs::write(
        root.join("ares-argv.json"),
        serde_json::to_vec(&argv).unwrap(),
    )
    .unwrap();
    let native = run(runner.bin(), &root, "native", &native_argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native slice failed at {root:?}"
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "exit differs at {root:?}"
    );

    let native = root.join("native/cwd/out");
    let ares = root.join("ares/cwd/out");
    let native_files = plate_files(&native);
    let ares_files = plate_files(&ares);
    let mut expected = (1..=plates)
        .map(|plate| format!("plate_{plate}.gcode"))
        .collect::<Vec<_>>();
    expected.sort_unstable();
    assert_eq!(native_files, expected, "Native plate set at {root:?}");

    let native_report = normalized_report(&native);
    assert_eq!(native_report["return_code"], 0, "Native result at {root:?}");
    let report_matches = normalized_report(&ares) == native_report;
    let gcode_diffs = native_files
        .iter()
        .filter(|file| ares_files.contains(file))
        .filter_map(|file| {
            first_gcode_difference(&native.join(file), &ares.join(file)).map(|line| (file, line))
        })
        .collect::<Vec<_>>();
    let extra = ares_files
        .iter()
        .filter(|file| !native_files.contains(file))
        .collect::<Vec<_>>();
    let missing = native_files
        .iter()
        .filter(|file| !ares_files.contains(file))
        .collect::<Vec<_>>();
    assert!(
        report_matches && extra.is_empty() && missing.is_empty() && gcode_diffs.is_empty(),
        "{root:?}: result JSON matches: {report_matches}; extra plates: {extra:?}; \
         missing plates: {missing:?}; first differing G-code line per common plate: {gcode_diffs:?}"
    );
}

fn plate_files(dir: &Path) -> Vec<String> {
    inventory(dir)
        .into_iter()
        .filter(|file| file.ends_with(".gcode"))
        .inspect(|file| {
            assert!(
                fs::metadata(dir.join(file)).unwrap().len() > 0,
                "{dir:?}/{file}"
            )
        })
        .collect()
}

fn first_gcode_difference(native: &Path, ares: &Path) -> Option<usize> {
    let native = normalized_gcode(native);
    let ares = normalized_gcode(ares);
    if native == ares {
        return None;
    }
    let n = native.split_inclusive(|byte| *byte == b'\n');
    let a = ares.split_inclusive(|byte| *byte == b'\n');
    Some(
        n.clone()
            .zip(a.clone())
            .position(|(n, a)| n != a)
            .unwrap_or_else(|| n.count().min(a.count()))
            + 1,
    )
}

fn thin_cuboid(edge: f32) -> [u8; 684] {
    let mut mesh = *include_bytes!("../../../../../tests/parity/cube10.stl");
    // Keep the cube's facet ordering and normals while placing its base at Z = 0.
    for triangle in mesh[84..].as_chunks_mut::<50>().0 {
        for vertex in triangle[12..48].as_chunks_mut::<12>().0 {
            for (axis, bytes) in vertex.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let value = f32::from_le_bytes(*bytes);
                bytes.copy_from_slice(&scale_coordinate(axis, value, edge).to_le_bytes());
            }
        }
    }
    mesh
}

fn scale_coordinate(axis: usize, value: f32, edge: f32) -> f32 {
    match axis {
        2 => ((value + 5.0) / 10.0) * 0.6,
        _ => (value / 10.0) * edge,
    }
}
