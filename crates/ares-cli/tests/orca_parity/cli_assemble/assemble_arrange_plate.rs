use std::{fs, path::Path};

use super::route_harness::{parity_fixture, run_ares, run_native};
use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    runner::OrcaRunner,
};

#[test]
fn assemble_arrange_zero_fresh_inputs_emit_no_plate_instance() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("assemble-arrange-plate-")
        .tempdir()
        .unwrap();
    let stl = fs::read(parity_fixture("cli-info/cube10-open.stl")).unwrap();
    let plain = fs::read(parity_fixture("export-stl-plain-raw/plain.3mf")).unwrap();
    let saved =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/adaptive/d15.3mf"))
            .unwrap();
    let cases: Vec<(&str, &str, Vec<u8>, Vec<&str>)> = vec![
        (
            "stl-arr0",
            "in.stl",
            stl.clone(),
            vec![
                "--assemble",
                "--arrange",
                "0",
                "--export-3mf",
                "out.3mf",
                "in.stl",
            ],
        ),
        (
            "plain-arr0",
            "in.3mf",
            plain.clone(),
            vec![
                "--assemble",
                "--arrange",
                "0",
                "--export-3mf",
                "out.3mf",
                "in.3mf",
            ],
        ),
        (
            "stl-arr1",
            "in.stl",
            stl,
            vec![
                "--assemble",
                "--arrange",
                "1",
                "--export-3mf",
                "out.3mf",
                "in.stl",
            ],
        ),
        (
            "saved-arr0",
            "in.3mf",
            saved,
            vec![
                "--assemble",
                "--arrange",
                "0",
                "--export-3mf",
                "out.3mf",
                "in.3mf",
            ],
        ),
    ];
    for (label, filename, bytes, args) in cases {
        let root = tmp.path().join(label);
        let (native_dir, ares_dir) = (root.join("native"), root.join("ares"));
        for dir in [&native_dir, &ares_dir] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join(filename), &bytes).unwrap();
        }
        let native = run_native(&runner, &native_dir, &args);
        let ares = run_ares(&ares_dir, None, &args);
        assert_eq!(native.code, Some(0), "{label} native: {}", native.stderr);
        assert_eq!(ares.code, Some(0), "{label} ares: {}", ares.stderr);
        let native_3mf = native_dir.join("out/out.3mf");
        let ares_3mf = ares_dir.join("out/out.3mf");
        compare_archive_members(
            &archive_members(&native_3mf),
            &archive_members(&ares_3mf),
            &ares_3mf,
        );
    }
}
