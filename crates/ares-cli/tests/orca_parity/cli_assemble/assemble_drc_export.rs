use std::fs;

use super::route_harness::{parity_fixture, preset_paths, run_ares, run_native};
use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    runner::OrcaRunner,
};

#[test]
fn assemble_export_3mf_accepts_drc_inputs() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("assemble-drc-export-")
        .tempdir()
        .unwrap();
    let drc = fs::read(parity_fixture("drc/cube_sequential.drc")).unwrap();
    let (settings, filament) = preset_paths();
    for (label, slice) in [
        ("unsliced", None),
        ("slice-0", Some("0")),
        ("slice-1", Some("1")),
    ] {
        let root = tmp.path().join(label);
        let (native_dir, ares_dir) = (root.join("native"), root.join("ares"));
        for dir in [&native_dir, &ares_dir] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("x.drc"), &drc).unwrap();
        }
        let mut args = vec![
            "--assemble",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
        ];
        if let Some(plate) = slice {
            args.extend(["--slice", plate]);
        }
        args.extend(["--export-3mf", "archive.3mf", "x.drc"]);
        let native = run_native(&runner, &native_dir, &args);
        let ares = run_ares(&ares_dir, None, &args);
        assert_eq!(native.code, Some(0), "{label} native: {}", native.stderr);
        assert_eq!(ares.code, Some(0), "{label} ares: {}", ares.stderr);
        let native_3mf = native_dir.join("out/archive.3mf");
        let ares_3mf = ares_dir.join("out/archive.3mf");
        assert!(native_3mf.exists() && ares_3mf.exists(), "{label}: archive");
        if label == "unsliced" {
            compare_archive_members(
                &archive_members(&native_3mf),
                &archive_members(&ares_3mf),
                &ares_3mf,
            );
        } else {
            assert!(
                archive_members(&ares_3mf)
                    .iter()
                    .any(|(name, _)| name == "Metadata/plate_1.json"),
                "{label}: plate"
            );
        }
    }
}
