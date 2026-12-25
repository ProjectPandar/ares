//! `--scale`, `--rotate*` and `--convert-unit` with `--export-3mf`.
use super::super::super::OrcaRunner;
use super::support::{cuboid, fixture, plain, stl};
use super::{Inputs, PRESETS};

/// Every slice selection, with one transform or a mixed order.
fn check_transforms(names: &str, presets: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inputs = Inputs::new(&runner);
    for options in [
        "--scale 1.5",
        "--rotate-y 90 --scale 0.8 --rotate 15 --ensure-on-bed",
        "--slice 0 --rotate-y 90 --scale 0.8 --rotate 15 --ensure-on-bed",
        "--slice 1 --scale 1.5",
    ] {
        inputs.check(&runner, (names, presets, options), 0);
    }
}

#[test]
fn transformed_stl_is_exported_like_native() {
    check_transforms("a", PRESETS);
}

#[test]
fn transformed_stls_are_exported_like_native() {
    check_transforms("a b", PRESETS);
}

#[test]
fn transformed_obj_is_exported_like_native() {
    check_transforms("obj", PRESETS);
}

#[test]
fn transformed_plain_project_is_exported_like_native() {
    check_transforms("plain", PRESETS);
}

#[test]
fn transformed_saved_project_is_exported_like_native() {
    check_transforms("saved", 0);
}

#[test]
fn transformed_saved_plates_are_exported_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inputs = Inputs::new(&runner);
    for options in [
        "--slice 2 --rotate 30",
        "--slice 1 --rotate 30 --repetitions 2",
        "--scale 1.5 --orient 1",
        "--slice 1 --scale 1.5 --orient 1",
    ] {
        inputs.check(&runner, ("saved", 0, options), 0);
    }
}

#[test]
fn unit_conversion_is_exported_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut inputs = Inputs::new(&runner);
    let meters = cuboid([0.0; 3], [0.02, 0.02, 0.01]);
    inputs.a = stl(std::slice::from_ref(&meters));
    inputs.plain = plain(&[meters]);
    inputs.obj = b"v 0 0 0\nv 0.02 0 0\nv 0.02 0.02 0\nv 0 0.02 0\nv 0 0 0.01\nv 0.02 0 0.01\n\
        v 0.02 0.02 0.01\nv 0 0.02 0.01\nf 1 3 2\nf 1 4 3\nf 5 6 7\nf 5 7 8\nf 1 2 6\nf 1 6 5\n\
        f 2 3 7\nf 2 7 6\nf 3 4 8\nf 3 8 7\nf 4 1 5\nf 4 5 8\n"
        .to_vec();
    for names in ["a", "plain", "obj"] {
        for slice in ["", "--slice 1 "] {
            let options = format!("{slice}--convert-unit --scale 1.2");
            inputs.check(&runner, (names, PRESETS, &options), 0);
        }
    }
    inputs.check(&runner, ("saved", 0, "--convert-unit"), 0);
}

#[test]
fn scale_factors_that_are_not_positive_exit_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inputs = Inputs::new(&runner);
    for (names, presets) in [("a", PRESETS), ("plain", PRESETS), ("saved", 0)] {
        for slice in ["", "--slice 1 "] {
            let options = format!("{slice}--scale 0");
            inputs.check(&runner, (names, presets, &options), 254);
        }
    }
}

#[test]
fn transforms_without_a_slicable_plate_exit_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut inputs = Inputs::new(&runner);
    inputs.check(&runner, ("saved", 0, "--slice 9 --scale 1.5"), 254);
    // No object fits the bed.
    for (names, options) in [
        ("plain", "--slice 1 --scale 100"),
        ("a", "--slice 0 --scale 100"),
    ] {
        inputs.check(&runner, (names, PRESETS, options), 206);
    }
    for (options, code) in [("--clone-objects 1,1", 254), ("--repetitions 2", 254)] {
        inputs.check(&runner, ("saved a", 0, options), code);
    }
    // Two cubes without a common plate: `--slice 0` finds none and `--slice 2` is empty.
    inputs.saved = fixture("aligned-seam-rotated-object/rotated-two-cubes.3mf");
    for option in [
        "--scale 1.5",
        "--rotate 30",
        "--ensure-on-bed",
        "--skip-objects 1",
    ] {
        inputs.check(&runner, ("saved", 0, &format!("--slice 0 {option}")), 206);
    }
    inputs.check(&runner, ("saved", 0, "--slice 2 --scale 1.5"), 250);
}
