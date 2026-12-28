//! Manual multi-extruder plates keep their saved `filament_maps` metadata in sliced 3MF exports
//! (`OrcaSlicer.cpp:6785-6867,7120-7130`, `bbs_3mf.cpp:8512-8534`).

use std::{fs, io::Read, path::Path};

use zip::ZipArchive;

use crate::{
    case_support::invoke_cli,
    runner::{OrcaRunner, repo_root},
};

const MANUAL_MULTI_NOZZLE: &str = "filament-group-flush-mechanisms/h2c_manual_multi_nozzle.3mf";
const MANUAL_TWO_FILAMENTS: &str =
    "filament-group-flush-mechanisms/h2c_manual_multi_nozzle_two_filaments.3mf";
const MANUAL_CARRYOVER: &str = "h2c-nozzle-carryover/nonzero-load-unload.3mf";

#[test]
fn manual_multi_nozzle_sliced_export_preserves_plate_filament_maps_like_native() {
    for (label, fixture, expected_map) in [
        ("multi", MANUAL_MULTI_NOZZLE, "1 2 1"),
        ("two-filaments", MANUAL_TWO_FILAMENTS, "1 2 2"),
        ("carryover", MANUAL_CARRYOVER, "1 2 2"),
    ] {
        compare(label, fixture, expected_map);
    }
}

fn compare(label: &str, fixture: &str, expected_map: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(format!("manual-plate-maps-{label}"));
    let input = repo_root().join("tests/parity").join(fixture);
    let args = [
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--export-3mf",
        "e.3mf",
        input.to_str().unwrap(),
    ];
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd).unwrap();
        assert_eq!(invoke_cli(bin, cwd, &args), Some(0), "{fixture}: {cwd:?}");
    }
    let expected_attr = format!("<metadata key=\"filament_maps\" value=\"{expected_map}\"/>");
    for member in [
        "Metadata/model_settings.config",
        "Metadata/slice_info.config",
    ] {
        let native_xml = read_member(&native.join("out/e.3mf"), member);
        let ares_xml = read_member(&ares.join("out/e.3mf"), member);
        assert!(
            native_xml.contains(&expected_attr),
            "{fixture} {member}: native missing {expected_attr}"
        );
        assert!(
            ares_xml.contains(&expected_attr),
            "{fixture} {member}: ares missing {expected_attr}\n{ares_xml}"
        );
        if member == "Metadata/slice_info.config" {
            assert_eq!(ares_xml, native_xml, "{fixture}: {member}");
        }
    }
}

fn read_member(archive_path: &Path, member: &str) -> String {
    let file = fs::File::open(archive_path).unwrap();
    let mut zip = ZipArchive::new(file).unwrap();
    let mut entry = zip.by_name(member).unwrap();
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    text
}
