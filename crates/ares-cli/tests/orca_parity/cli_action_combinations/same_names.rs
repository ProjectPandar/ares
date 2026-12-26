#![cfg(target_os = "linux")]

use super::rework::run_cases;

#[test]
fn same_name_inputs_and_resolution_match_native() {
    let a = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let lower = vec![
        ("a/part.stl".to_owned(), "tests/parity/cube10.stl"),
        ("b/part.stl".to_owned(), "tests/parity/overhang.stl"),
    ];
    let upper = vec![
        ("a/part.stl".to_owned(), "tests/parity/cube10.stl"),
        ("b/PART.stl".to_owned(), "tests/parity/overhang.stl"),
    ];
    let distinct = vec![
        ("x_2.stl".to_owned(), "tests/parity/cube10.stl"),
        ("x.stl".to_owned(), "tests/parity/overhang.stl"),
    ];
    let cases = vec![
        (
            "no-presets-stl-same-name".to_owned(),
            a(&["--export-stl"]),
            lower.clone(),
        ),
        (
            "no-presets-stls-same-name".to_owned(),
            a(&["--export-stls", "out/stls"]),
            lower.clone(),
        ),
        (
            "no-presets-stl-case-name".to_owned(),
            a(&["--export-stl"]),
            upper.clone(),
        ),
        (
            "export-stls-clone-1-3".to_owned(),
            a(&["--export-stls", "out/stls", "--clone-objects", "1,3"]),
            lower.clone(),
        ),
        (
            "export-stls-clone-1-3-ids".to_owned(),
            a(&[
                "--export-stls",
                "out/stls",
                "--clone-objects",
                "1,3",
                "--load-filament-ids",
                "1,1",
            ]),
            lower.clone(),
        ),
        (
            "export-stls-clone-2-2".to_owned(),
            a(&["--export-stls", "out/stls", "--clone-objects", "2,2"]),
            lower.clone(),
        ),
        (
            "export-stls-clone-2-2-ids".to_owned(),
            a(&[
                "--export-stls",
                "out/stls",
                "--clone-objects",
                "2,2",
                "--load-filament-ids",
                "1,1",
            ]),
            lower.clone(),
        ),
        (
            "export-stls-clone-2-1".to_owned(),
            a(&["--export-stls", "out/stls", "--clone-objects", "2,1"]),
            lower.clone(),
        ),
        (
            "export-stls-clone-2-1-ids".to_owned(),
            a(&[
                "--export-stls",
                "out/stls",
                "--clone-objects",
                "2,1",
                "--load-filament-ids",
                "1,1",
            ]),
            lower.clone(),
        ),
        (
            "export-stls-ids".to_owned(),
            a(&["--export-stls", "out/stls", "--load-filament-ids", "1,1"]),
            lower.clone(),
        ),
        (
            "export-stl-clone-1-3".to_owned(),
            a(&["--export-stl", "--clone-objects", "1,3"]),
            lower.clone(),
        ),
        (
            "export-stl-clone-2-2".to_owned(),
            a(&["--export-stl", "--clone-objects", "2,2"]),
            lower.clone(),
        ),
        (
            "export-stl-ids".to_owned(),
            a(&["--export-stl", "--load-filament-ids", "1,1"]),
            lower.clone(),
        ),
        (
            "export-3mf-resolution".to_owned(),
            a(&[
                "--export-3mf",
                "x.3mf",
                "--load-filament-ids",
                "1,1",
                "--resolution",
                "0",
            ]),
            distinct.clone(),
        ),
        (
            "export-3mf-slice0-resolution".to_owned(),
            a(&[
                "--slice",
                "0",
                "--export-3mf",
                "x.3mf",
                "--load-filament-ids",
                "1,1",
                "--resolution",
                "0",
            ]),
            distinct,
        ),
        (
            "export-3mf-slice1-same-name-ids".to_owned(),
            a(&[
                "--slice",
                "1",
                "--export-3mf",
                "x.3mf",
                "--load-filament-ids",
                "1,1",
            ]),
            lower,
        ),
    ];
    run_cases(&cases);
}
