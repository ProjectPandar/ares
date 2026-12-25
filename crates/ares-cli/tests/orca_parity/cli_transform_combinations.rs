#![cfg(target_os = "linux")]

use std::fs;

const PRESETS: [&str; 4] = [
    "--load-settings",
    "tests/parity/cli-explicit-machine-limits/machine.json;tests/parity/cli-explicit-machine-limits/process.json",
    "--load-filaments",
    "tests/parity/cli-explicit-machine-limits/filament.json",
];

struct Case<'a> {
    name: &'a str,
    args: &'a [&'a str],
    inputs: &'a [(&'a str, &'a str)],
    presets: bool,
    ignore_orientation_stdout: bool,
}

fn run_cases(cases: &[Case<'_>]) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = crate::runner::repo_root();
    let presets = PRESETS
        .iter()
        .map(|value| {
            if value.starts_with("tests/") {
                value
                    .split(';')
                    .map(|part| repo.join(part).display().to_string())
                    .collect::<Vec<_>>()
                    .join(";")
            } else {
                (*value).to_owned()
            }
        })
        .collect::<Vec<_>>();
    let mut failures = Vec::new();
    for case in cases {
        let root = tempfile::Builder::new()
            .prefix("cli-transform-")
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input_dir = root.join("input");
        fs::create_dir_all(&input_dir).unwrap();
        let mut paths = Vec::new();
        for (name, source) in case.inputs {
            let path = input_dir.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::copy(repo.join(source), &path).unwrap();
            paths.push(path.display().to_string());
        }
        let mut args: Vec<String> = ["--debug", "0", "--outputdir", "out"]
            .into_iter()
            .map(String::from)
            .collect();
        if case.presets {
            args.extend(presets.iter().cloned());
        }
        args.extend(case.args.iter().map(|arg| (*arg).to_owned()));
        args.extend(paths);
        let compare = if case.ignore_orientation_stdout {
            super::action_combinations::compare::compare_case_ignoring_orientation_stdout
        } else {
            super::action_combinations::compare::compare_case
        };
        if let Err(error) = compare(&runner, &root, &args) {
            failures.push(format!("{}: {error}", case.name));
        }
        let _ = fs::remove_dir_all(&root);
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn transform_combinations_match_native() {
    let overhang = ("overhang.stl", "tests/parity/overhang.stl");
    let cube = ("cube10.stl", "tests/parity/cube10.stl");
    let cube_b = (
        "b.stl",
        "tests/parity/cli-explicit-machine-limits/cube10.stl",
    );
    let obj = ("cube.obj", "tests/parity/export-stl-direct/cube.obj");
    let plain = ("plain.3mf", "tests/parity/export-stl-plain-raw/plain.3mf");
    let painted = (
        "painted-blocked.3mf",
        "tests/parity/saved-precise-seam-volumes/painted-blocked.3mf",
    );
    let instances = (
        "rotated-duplicate.3mf",
        "tests/parity/saved-multipart-affine-instances/rotated-duplicate.3mf",
    );
    let prism = (
        "saved.3mf",
        "tests/parity/interface-shells/two-region-prism.3mf",
    );
    let cases = [
        Case {
            name: "stl-info-rotate",
            args: &["--info", "--rotate", "45"],
            inputs: &[overhang],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "stl-slice-rotate-x",
            args: &["--slice", "1", "--rotate-x", "30"],
            inputs: &[overhang],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "stl-slice-rotate-y-empty-layer",
            args: &["--slice", "1", "--rotate-y", "30"],
            inputs: &[overhang],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "stl-export-stls-clone-rotate",
            args: &[
                "--export-stls",
                "out/stls",
                "--rotate",
                "45",
                "--clone-objects",
                "2,2",
                "--load-filament-ids",
                "1,1",
            ],
            inputs: &[cube, overhang],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "stl-slice-clone-rotate-ids",
            args: &[
                "--slice",
                "1",
                "--rotate",
                "45",
                "--clone-objects",
                "2,2",
                "--load-filament-ids",
                "1,1",
            ],
            inputs: &[cube, cube_b],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "obj-export-stl-rotate",
            args: &["--export-stl", "--rotate", "45"],
            inputs: &[obj],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "plain-slice-rotate",
            args: &["--slice", "1", "--rotate", "45"],
            inputs: &[plain],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "plain-export-stl-scale",
            args: &["--export-stl", "--scale", "2"],
            inputs: &[plain],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "stl-export-settings-rotate",
            args: &["--export-settings", "out/s.json", "--rotate", "45"],
            inputs: &[overhang],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-painted-export-stl-rotate",
            args: &["--export-stl", "--rotate", "45"],
            inputs: &[painted],
            presets: false,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-painted-slice-rotate-scale",
            args: &["--slice", "1", "--rotate", "45", "--scale", "1.5"],
            inputs: &[painted],
            presets: false,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-instances-export-stls-scale",
            args: &["--export-stls", "out/stls", "--scale", "2"],
            inputs: &[instances],
            presets: false,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "mixed-order-rotate-scale-orient-rotate-x",
            args: &[
                "--info",
                "--rotate",
                "30",
                "--scale",
                "2",
                "--orient",
                "1",
                "--rotate-x",
                "10",
            ],
            inputs: &[overhang],
            presets: true,
            ignore_orientation_stdout: true,
        },
        Case {
            name: "mixed-order-reversed",
            args: &[
                "--info",
                "--rotate-x",
                "10",
                "--scale",
                "2",
                "--orient",
                "1",
                "--rotate",
                "30",
            ],
            inputs: &[overhang],
            presets: true,
            ignore_orientation_stdout: true,
        },
        Case {
            name: "mixed-order-repeated-rotate",
            args: &["--info", "--rotate", "30", "--scale", "2", "--rotate", "10"],
            inputs: &[overhang],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "mixed-order-rotate-ground-scale",
            args: &[
                "--info",
                "--rotate-x",
                "30",
                "--ground-largest-face",
                "--scale",
                "1.5",
            ],
            inputs: &[overhang],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "mixed-order-ground-rotate-scale",
            args: &[
                "--info",
                "--ground-largest-face",
                "--rotate-x",
                "30",
                "--scale",
                "1.5",
            ],
            inputs: &[overhang],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "scale-zero-slice0",
            args: &["--slice", "0", "--scale", "0"],
            inputs: &[overhang],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "scale-negative-saved-slice",
            args: &["--slice", "1", "--scale", "-1"],
            inputs: &[prism],
            presets: false,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "inspect-conflict-slice0-layer-height",
            args: &[
                "--slice",
                "0",
                "--inspect-mesh",
                "1",
                "--layer-height",
                "0.24",
            ],
            inputs: &[cube],
            presets: false,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "inspect-conflict-strict",
            args: &[
                "--strict",
                "--slice",
                "1",
                "--inspect-mesh",
                "1",
                "--layer-height",
                "0.24",
            ],
            inputs: &[cube],
            presets: false,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "inspect-plane-order-obj-rotate-x",
            args: &["--inspect-mesh", "--rotate-x", "30"],
            inputs: &[obj],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "inspect-plane-order-saved-rotate-y",
            args: &["--inspect-mesh", "--rotate-y", "30"],
            inputs: &[prism],
            presets: false,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-assemble-arrange1-slice0",
            args: &["--slice", "0", "--assemble", "--arrange", "1"],
            inputs: &[(
                "inch.3mf",
                "tests/parity/export-stl-saved-project/saved.3mf",
            )],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-assemble-scale-arrange1-slice0",
            args: &[
                "--assemble",
                "--scale",
                "0.5",
                "--slice",
                "0",
                "--arrange",
                "1",
            ],
            inputs: &[(
                "inch.3mf",
                "tests/parity/export-stl-saved-project/saved.3mf",
            )],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-assemble-arrange0-slice0",
            args: &["--slice", "0", "--assemble", "--arrange", "0"],
            inputs: &[(
                "inch.3mf",
                "tests/parity/export-stl-saved-project/saved.3mf",
            )],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-assemble-noarrange-slice0",
            args: &["--slice", "0", "--assemble"],
            inputs: &[(
                "inch.3mf",
                "tests/parity/export-stl-saved-project/saved.3mf",
            )],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-assemble-info",
            args: &["--info", "--assemble"],
            inputs: &[(
                "two.3mf",
                "tests/parity/interface-shells/two-region-prism.3mf",
            )],
            presets: false,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "stl-assemble-info",
            args: &["--info", "--assemble"],
            inputs: &[cube],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-stl-info-input-order",
            args: &["--info"],
            inputs: &[
                (
                    "conv.3mf",
                    "tests/parity/interface-shells/two-region-prism.3mf",
                ),
                ("big.stl", "tests/parity/overhang.stl"),
            ],
            presets: false,
            ignore_orientation_stdout: false,
        },
    ];
    run_cases(&cases);
}
