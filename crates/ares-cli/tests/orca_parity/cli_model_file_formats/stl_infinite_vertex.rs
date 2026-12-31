use crate::runner::OrcaRunner;

use super::support::{assert_cli_equal, box_stl, invoke, new_root, presets};

#[test]
fn stl_infinite_vertex_slices_and_exports_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = box_stl(f32::INFINITY);
    for (name, vendor, printer) in [
        ("slice-mk4", "Prusa", "Prusa MK4 0.4 nozzle"),
        ("slice-p1s", "BBL", "Bambu Lab P1S 0.4 nozzle"),
    ] {
        let root = new_root(name);
        let presets = presets(&root, "presets", vendor, printer);
        let invocation = invoke(
            &runner,
            &root,
            &[("inf.stl", &input)],
            &[
                "--load-settings",
                &presets.settings,
                "--load-filaments",
                &presets.filaments,
                "--slice",
                "0",
                "--outputdir",
                "out",
            ],
            &["inf.stl"],
        );
        assert_eq!(invocation.native.status.code(), Some(206), "{name}");
        assert_cli_equal(name, &invocation);
    }
    for (name, extra) in [
        ("export-stl", &["--export-stl", "--outputdir", "out"][..]),
        ("export-3mf", &["--export-3mf", "out/p.3mf"][..]),
    ] {
        let root = new_root(name);
        let invocation = invoke(&runner, &root, &[("inf.stl", &input)], extra, &["inf.stl"]);
        assert!(invocation.native.status.success(), "{name}");
        assert_cli_equal(name, &invocation);
    }
}

#[test]
fn stl_infinite_vertex_pair_routes_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inf = box_stl(f32::INFINITY);
    let cube = cube_vertex_colors();
    for (name, extra, expected) in [
        (
            "pair-slice0",
            &["--slice", "0", "--outputdir", "out"][..],
            Some(0),
        ),
        (
            "pair-scale",
            &["--scale", "2", "--slice", "0", "--outputdir", "out"][..],
            Some(0),
        ),
        (
            "pair-rotate-x",
            &["--rotate-x", "30", "--slice", "0", "--outputdir", "out"][..],
            Some(0),
        ),
        (
            "pair-ensure-on-bed",
            &["--ensure-on-bed", "--slice", "0", "--outputdir", "out"][..],
            Some(0),
        ),
        (
            "pair-repetitions",
            &["--repetitions", "2", "--slice", "1", "--outputdir", "out"][..],
            Some(254),
        ),
    ] {
        let root = new_root(name);
        let presets = presets(&root, "presets", "Prusa", "Prusa MK4 0.4 nozzle");
        let mut arguments = vec![
            "--load-settings",
            &presets.settings,
            "--load-filaments",
            &presets.filaments,
        ];
        arguments.extend_from_slice(extra);
        let invocation = invoke(
            &runner,
            &root,
            &[("cube.obj", &cube), ("inf.stl", &inf)],
            &arguments,
            &["cube.obj", "inf.stl"],
        );
        assert_eq!(invocation.native.status.code(), expected, "{name}");
        assert_cli_equal(name, &invocation);
    }
}

fn cube_vertex_colors() -> Vec<u8> {
    b"v -5.0 -5.0 0.0 1 0 0
v 5.0 -5.0 0.0 1 0 0
v 5.0 5.0 0.0 1 0 0
v -5.0 5.0 0.0 1 0 0
v -5.0 -5.0 10.0 1 0 0
v 5.0 -5.0 10.0 1 0 0
v 5.0 5.0 10.0 1 0 0
v -5.0 5.0 10.0 1 0 0
f 1 3 2
f 1 4 3
f 5 6 7
f 5 7 8
f 1 2 6
f 1 6 5
f 3 4 8
f 3 8 7
f 1 5 8
f 1 8 4
f 2 3 7
f 2 7 6
"
    .to_vec()
}
