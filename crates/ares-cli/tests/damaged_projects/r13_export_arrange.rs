use std::io::Read;

use super::support::{Runner, compare, replace_members};

const MK4: &[u8] = include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const X1C: &[u8] = include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");

fn member(input: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn nonprintable_plate() -> Vec<u8> {
    let text = String::from_utf8(member(SIMPLE, "3D/3dmodel.model")).unwrap();
    let changed = text.replacen("printable=\"1\"", "printable=\"0\"", 1);
    replace_members(SIMPLE, &[("3D/3dmodel.model", Some(changed.into_bytes()))])
}

fn action_order(export: &[&str], slice_args: &[&str], before: bool) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    if before {
        args.extend(export.iter().map(|arg| (*arg).to_owned()));
        args.extend(slice_args.iter().map(|arg| (*arg).to_owned()));
    } else {
        args.extend(slice_args.iter().map(|arg| (*arg).to_owned()));
        args.extend(export.iter().map(|arg| (*arg).to_owned()));
    }
    args
}

fn check_arrange_failure(
    runner: &Runner,
    (name, input): (&str, &[u8]),
    export: &[&str],
    before: bool,
) {
    let args = action_order(
        export,
        &["--slice", "1", "--scale", "40", "--arrange", "1"],
        before,
    );
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let label = format!("{name}-{export:?}-{before}");
    let (native, _) = compare(runner, &label, (name, input), &refs, |_| {});
    assert_eq!(native.code, Some(235), "{label}");
}

#[test]
fn arrange_failure_maps_to_native_error_on_three_inputs() {
    let Some(runner) = Runner::from_env("r13-arrange-failure") else {
        return;
    };
    let inputs = [
        ("mk4-stock.3mf", MK4),
        ("x1c-stock.3mf", X1C),
        ("two-plates.3mf", TWO_PLATES),
    ];
    for input in inputs {
        for export in [&["--export-stl"][..], &["--export-stls", "out"][..]] {
            for before in [true, false] {
                check_arrange_failure(&runner, input, export, before);
            }
        }
    }
}

fn check_plate_case(
    runner: &Runner,
    (name, input): (&str, &[u8]),
    (case, slice_args, expected): (&str, &[&str], Option<i32>),
    before: bool,
) {
    let args = action_order(&["--export-stl"], slice_args, before);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let label = format!("{name}-{case}-{before}");
    let (native, _) = compare(runner, &label, (name, input), &refs, |_| {});
    if let Some(expected) = expected {
        assert_eq!(native.code, Some(expected), "{label}");
    }
}

#[test]
fn plate_and_repetition_arguments_match_native_in_both_orders() {
    let Some(runner) = Runner::from_env("r13-plate-arguments") else {
        return;
    };
    let cases: &[(&str, &[&str], Option<i32>)] = &[
        ("slice-5", &["--slice", "5"], None),
        ("slice-1", &["--slice", "-1"], None),
        ("repetitions", &["--slice", "1", "--repetitions", "3"], None),
        (
            "skip-objects",
            &["--slice", "1", "--skip-objects", "99999"],
            None,
        ),
        ("scale", &["--slice", "1", "--scale", "40"], None),
        (
            "scale-arrange",
            &["--slice", "1", "--scale", "40", "--arrange", "1"],
            Some(235),
        ),
    ];
    let inputs = [
        ("mk4-stock.3mf", MK4),
        ("x1c-stock.3mf", X1C),
        ("two-plates.3mf", TWO_PLATES),
    ];
    for input in inputs {
        for case in cases {
            for before in [true, false] {
                check_plate_case(&runner, input, *case, before);
            }
        }
        let args = ["--slice", "0", "--repetitions", "3", "--export-stl"];
        let (native, _) = compare(&runner, "slice-0-repetitions", input, &args, |_| {});
        assert_eq!(native.code, Some(254), "{}: slice-0-repetitions", input.0);
    }
}

fn check_nonprintable(runner: &Runner, input: &[u8], (label, args, code): (&str, &[&str], i32)) {
    let (native, _) = compare(runner, label, ("saved.3mf", input), args, |_| {});
    assert_eq!(native.code, Some(code), "{label}");
}

#[test]
fn nonprintable_plate_arrange_matches_native() {
    let Some(runner) = Runner::from_env("r13-nonprintable-arrange") else {
        return;
    };
    let input = nonprintable_plate();
    let cases: &[(&str, &[&str], i32)] = &[
        ("export-only", &["--export-stl", "--arrange", "1"], 0),
        (
            "export-before-slice",
            &["--export-stl", "--slice", "1", "--arrange", "1"],
            206,
        ),
        (
            "slice-before-export",
            &["--slice", "1", "--export-stl", "--arrange", "1"],
            206,
        ),
        (
            "plural-before-slice",
            &["--export-stls", "out", "--slice", "1", "--arrange", "1"],
            206,
        ),
        (
            "allow-rotations",
            &[
                "--export-stl",
                "--slice",
                "1",
                "--arrange",
                "1",
                "--allow-rotations",
            ],
            206,
        ),
    ];
    for case in cases {
        check_nonprintable(&runner, &input, *case);
    }
}
