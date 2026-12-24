use crate::runner::OrcaRunner;

use super::support::{compare_case, save_mk4};

const INVALID: &[u8] =
    include_bytes!("../../../../../tests/parity/spiral-vase-admission/two-object-by-layer.3mf");
const STRICT_WARNING: &[u8] = include_bytes!(
    "../../../../../tests/parity/spiral-vase-admission/two-object-by-object-apart.3mf"
);

#[test]
fn no_check_boolean_accepts_equals_values_and_false_turns_it_off() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (name, args) in [
        (
            "no-check-eq-false-before",
            &[
                "--debug",
                "0",
                "--no-check=false",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
        ),
        (
            "no-check-eq-false-after",
            &[
                "--debug",
                "0",
                "--slice",
                "1",
                "--no-check=false",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
        ),
        (
            "no-check-eq-true-before",
            &[
                "--debug",
                "0",
                "--no-check=true",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
        ),
    ] {
        compare_case(&runner, name, INVALID, &|_| {}, (args, 205));
    }
}

#[test]
fn no_check_boolean_false_skips_the_strict_pair_check() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (name, args, exit) in [
        (
            "no-check-eq-false-strict",
            &[
                "--debug",
                "0",
                "--strict",
                "--no-check=false",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
            156,
        ),
        (
            "no-check-eq-true-strict",
            &[
                "--debug",
                "0",
                "--strict",
                "--no-check=true",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
            254,
        ),
        (
            "no-check-eq-false-strict-reversed",
            &[
                "--debug",
                "0",
                "--no-check=false",
                "--strict",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
            156,
        ),
    ] {
        compare_case(&runner, name, STRICT_WARNING, &|_| {}, (args, exit));
    }
}

#[test]
fn no_check_eq_false_stays_an_inspect_action() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (_, saved) = save_mk4(&runner);
    for (name, args) in [
        (
            "no-check-eq-false-inspect-mesh",
            &[
                "--debug",
                "0",
                "--inspect-mesh",
                "--no-check=false",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
        ),
        (
            "no-check-eq-false-inspect-paint",
            &[
                "--debug",
                "0",
                "--inspect-paint",
                "--slice",
                "1",
                "--no-check=false",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
        ),
    ] {
        compare_case(&runner, name, &saved, &|_| {}, (args, 254));
    }
}
