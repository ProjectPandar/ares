//! OrcaSlicer 2.5.0 `GCode.cpp:8575-8584,8603-8644`.

use std::fs;

use crate::{
    OrcaRunner,
    golden::compare_ordered_bytes_generator_only,
    runner::{
        application::cli_command,
        native_api_cli::{NativeCase, sha},
    },
};

#[test]
fn active_scarf_keeps_the_unclipped_pre_wipe_approach() {
    compare(
        "target",
        include_bytes!("../../../../tests/parity/scarf-pre-external-wipe-tail/target.3mf"),
        "61bed0af89161988703a39dc835b1610ba9c833768ecdc62bc93e1eec4143c48",
        (true, true),
    );
}

#[test]
fn scarf_pre_wipe_with_zero_gap_matches_native() {
    compare(
        "zero-gap",
        include_bytes!("../../../../tests/parity/scarf-pre-external-wipe-tail/zero-gap.3mf"),
        "d9e49c825c8479fb3d8f615a9bed3d0ee1a41c4e8bc01493d78a23104456961d",
        (true, true),
    );
}

#[test]
fn ordinary_pre_wipe_with_positive_gap_matches_native() {
    compare(
        "scarf-off",
        include_bytes!("../../../../tests/parity/scarf-pre-external-wipe-tail/scarf-off.3mf"),
        "82ddd743b5c2ea278d6e293345fcfcb2936c86bfdb40d9f2b0abd3a51acc6bd8",
        (false, true),
    );
}

#[test]
fn scarf_with_positive_gap_and_no_pre_wipe_matches_native() {
    compare(
        "wipe-off",
        include_bytes!("../../../../tests/parity/scarf-pre-external-wipe-tail/wipe-off.3mf"),
        "f8d91ff6d4a625106a1056f697abcedf8db92c9ee80c5755e8a2109a8a3385af",
        (true, false),
    );
}

fn compare(label: &str, project: &[u8], digest: &str, activity: (bool, bool)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(sha(project), digest);
    let case = NativeCase::slice_live(&runner, project, &format!("scarf-pre-wipe-{label}-"));
    let output = case.root.join("ares.cli.gcode");
    let cli = cli_command()
        .args(["slice", "-o"])
        .arg(&output)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "Ares {:?}: {cli:?}", case.root);
    check_native_outer_wall(&case.native, activity);
    compare_ordered_bytes_generator_only(case.native.as_bytes(), &fs::read(output).unwrap())
        .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}

fn check_native_outer_wall(gcode: &str, (scarf, pre_wipe): (bool, bool)) {
    let (_, layer) = gcode
        .split_once("; CHANGE_LAYER\n; Z_HEIGHT: 0.4\n")
        .expect("Native second layer");
    let outer_wall = layer
        .lines()
        .take_while(|line| *line != "; CHANGE_LAYER")
        .skip_while(|line| *line != "; FEATURE: Outer wall")
        .skip(1)
        .take_while(|line| !line.starts_with("; FEATURE: "));
    let mut deposited = false;
    let mut saw_ramp = false;
    let mut saw_return = false;
    for line in outer_wall {
        let Some(args) = line.strip_prefix("G1 ") else {
            continue;
        };
        let mut words = args.split(';').next().unwrap().split_ascii_whitespace();
        if !words.clone().any(|word| word.starts_with(['X', 'Y'])) {
            continue;
        }
        let z = words.clone().find_map(|word| word.strip_prefix('Z'));
        let e = words.clone().find_map(|word| word.strip_prefix('E'));
        saw_return |=
            !deposited && z.is_none() && e.is_none() && !words.any(|word| word.starts_with('F'));
        if e.is_some_and(|value| value.parse::<f64>().unwrap() > 0.0) {
            deposited = true;
            saw_ramp |= z.is_some_and(|value| (0.2..0.4).contains(&value.parse::<f64>().unwrap()));
        }
    }
    assert!(deposited, "Native deposits the second-layer outer wall");
    assert_eq!(saw_ramp, scarf, "Native outer-wall scarf activity");
    assert_eq!(saw_return, pre_wipe, "Native XY return before deposition");
}
