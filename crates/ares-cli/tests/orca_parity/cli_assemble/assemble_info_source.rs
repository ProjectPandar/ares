use std::fs;

use super::route_harness::{assert_equal_outputs, parity_fixture, run_ares, run_native};
use crate::runner::OrcaRunner;

#[test]
fn assemble_info_single_mesh_uses_empty_source_header() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("assemble-info-source-")
        .tempdir()
        .unwrap();
    let fixtures = [
        (
            "x.obj",
            fs::read(parity_fixture("export-stl-direct/cube.obj")).unwrap(),
        ),
        (
            "x.drc",
            fs::read(parity_fixture("drc/cube_sequential.drc")).unwrap(),
        ),
        ("x.stl", fs::read(parity_fixture("cube10.stl")).unwrap()),
    ];
    for (label, assemble) in [("plain", false), ("assembled", true)] {
        for (filename, bytes) in &fixtures {
            let root = tmp.path().join(format!("{label}-{filename}"));
            let (native_dir, ares_dir) = (root.join("native"), root.join("ares"));
            for dir in [&native_dir, &ares_dir] {
                fs::create_dir_all(dir).unwrap();
                fs::write(dir.join(filename), bytes).unwrap();
            }
            let mut args = vec!["--info"];
            if assemble {
                args.insert(0, "--assemble");
            }
            args.push(filename);
            let native = run_native(&runner, &native_dir, &args);
            let ares = run_ares(&ares_dir, None, &args);
            assert_equal_outputs(&format!("{label}-{filename}"), &native, &ares);
        }
    }
}
