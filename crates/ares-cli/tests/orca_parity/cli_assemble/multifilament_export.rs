//! `OrcaSlicer.cpp:1953-3495,3857-4023,5627,7340-7405`:
//! `--assemble --load-filament-ids 1,2 --slice 0|1 --export-3mf` prepares the
//! multi-filament flush matrix before wipe-tower arrangement and writes the
//! post-slice `Metadata/project_settings.config` into the exported 3MF.

use std::{fs, path::PathBuf};

use super::{
    normalized_gcode,
    route_harness::{run_ares, run_native},
    square_stl,
};
use crate::{
    case_support::export_3mf_sliced::comparator::{
        compare_members, exclude_wipe_tower_bbox, read_members,
    },
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

fn system_profile(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../OrcaSlicer/resources/profiles")
        .join(rel)
}

#[test]
fn assemble_multifilament_slice_export_3mf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("assemble-multifil-3mf-")
        .tempdir()
        .unwrap();
    let c1 = tmp.path().join("c1.stl");
    let c2 = tmp.path().join("c2.stl");
    fs::write(&c1, square_stl([0.0, 0.0], 10.0, 10.0)).unwrap();
    fs::write(&c2, square_stl([12.0, 0.0], 10.0, 10.0)).unwrap();

    let settings = format!(
        "{};{}",
        system_profile("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json").display(),
        system_profile("BBL/process/0.20mm Standard @BBL X1C.json").display(),
    );
    let filaments = format!(
        "{};{}",
        system_profile("BBL/filament/Bambu PLA Basic @BBL X1C.json").display(),
        system_profile("BBL/filament/Bambu PLA Matte @BBL X1C.json").display(),
    );

    for slice_arg in ["0", "1"] {
        let n = tmp.path().join(format!("native-{slice_arg}"));
        let a = tmp.path().join(format!("ares-{slice_arg}"));
        fs::create_dir_all(&n).unwrap();
        fs::create_dir_all(&a).unwrap();

        let args = [
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filaments.as_str(),
            "--assemble",
            "--load-filament-ids",
            "1,2",
            "--slice",
            slice_arg,
            "--export-3mf",
            "out.3mf",
            "--outputdir",
            "out",
            c1.to_str().unwrap(),
            c2.to_str().unwrap(),
        ];

        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0), "native failed: {}", native.stderr);
        assert_eq!(
            ares.code, native.code,
            "exit mismatch:\nares stderr: {}\nnative stderr: {}",
            ares.stderr, native.stderr
        );
        assert_eq!(ares.stdout, native.stdout, "stdout mismatch");
        assert_eq!(ares.stderr, native.stderr, "stderr mismatch");
        assert_eq!(
            normalized_gcode(&a.join("out/plate_1.gcode")),
            normalized_gcode(&n.join("out/plate_1.gcode")),
            "plate_1.gcode mismatch for --slice {slice_arg}"
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(a.join("out/result.json")).unwrap()),
            result_comparison_bytes(&fs::read(n.join("out/result.json")).unwrap()),
            "result.json mismatch for --slice {slice_arg}"
        );

        let mut native_members = read_members(&n.join("out/out.3mf"));
        let mut ares_members = read_members(&a.join("out/out.3mf"));
        exclude_wipe_tower_bbox(&mut native_members);
        exclude_wipe_tower_bbox(&mut ares_members);
        compare_members(native_members, ares_members);
    }
}
