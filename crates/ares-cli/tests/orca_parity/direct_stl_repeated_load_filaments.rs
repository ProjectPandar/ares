use super::{OrcaRunner, OsString, Path, Value, fixture_inputs, fs, json, slice};

#[test]
fn repeated_filaments_before_slice_match_native() {
    compare(
        |a, b, _| vec!["--load-filaments", a, "--load-filaments", b, "--slice", "0"],
        false,
        true,
    );
}

#[test]
fn repeated_filaments_after_slice_match_native() {
    compare(
        |a, b, _| vec!["--slice", "0", "--load-filaments", a, "--load-filaments", b],
        false,
        true,
    );
}

#[test]
fn repeated_filaments_on_either_side_of_slice_match_native() {
    compare(
        |a, b, _| vec!["--load-filaments", a, "--slice", "0", "--load-filaments", b],
        false,
        true,
    );
}

#[test]
fn repeated_filaments_in_reverse_order_match_native() {
    compare(
        |a, b, _| vec!["--slice", "0", "--load-filaments", a, "--load-filaments", b],
        true,
        true,
    );
}

#[test]
fn joined_filaments_before_slice_match_native() {
    compare(
        |_, _, joined| vec!["--load-filaments", joined, "--slice", "0"],
        false,
        true,
    );
}

#[test]
fn joined_filaments_after_slice_match_native() {
    compare(
        |_, _, joined| vec!["--slice", "0", "--load-filaments", joined],
        false,
        true,
    );
}

#[test]
fn joined_filaments_in_reverse_order_match_native() {
    compare(
        |_, _, joined| vec!["--slice", "0", "--load-filaments", joined],
        true,
        true,
    );
}

#[test]
fn joined_filaments_keep_the_default_slot_like_native() {
    compare(
        |_, _, joined| vec!["--slice", "0", "--load-filaments", joined],
        false,
        false,
    );
}

const MARKERS: [&str; 2] = ["; W9 active filament A", "; W9 active filament B"];

pub(super) fn write_distinct_filaments(root: &Path, filament: &str) -> [std::path::PathBuf; 2] {
    let mut preset: Value = serde_json::from_slice(&fs::read(filament).unwrap()).unwrap();
    let files = [root.join("filament-a.json"), root.join("filament-b.json")];
    for (path, marker) in files.iter().zip(MARKERS) {
        preset["filament_start_gcode"] = json!([marker]);
        fs::write(path, serde_json::to_vec_pretty(&preset).unwrap()).unwrap();
    }
    files
}

fn compare(
    actions: impl for<'a> FnOnce(&'a str, &'a str, &'a str) -> Vec<&'a str>,
    reverse: bool,
    select_second: bool,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament, input) = fixture_inputs(root);
    let [a, b] = write_distinct_filaments(root, &filament);
    let (a, b) = (a.to_str().unwrap(), b.to_str().unwrap());
    let (first, second) = if reverse { (b, a) } else { (a, b) };
    let joined = format!("{first};{second}");
    let mut argv = vec![
        "--debug",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
    ];
    argv.extend(actions(first, second, &joined));
    if select_second {
        argv.extend(["--load-filament-ids", "2"]);
    }
    let argv = argv
        .into_iter()
        .map(OsString::from)
        .chain([input.into_os_string()])
        .collect::<Vec<_>>();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let (native_report, native_gcode) = slice(runner.bin(), root, "native", &argv);
    assert_eq!(native_report["plate_index"], 0, "{root:?}");
    assert_eq!(native_report["sliced_plates"][0]["id"], 1, "{root:?}");
    let slot = if select_second {
        "; filament: 2"
    } else {
        "; filament: 1"
    };
    let marker = MARKERS[usize::from(select_second && !reverse)];
    let gcode_text = std::str::from_utf8(&native_gcode).unwrap();
    assert!(gcode_text.lines().any(|line| line == slot), "{root:?}");
    assert!(gcode_text.lines().any(|line| line == marker), "{root:?}");

    let (ares_report, ares_gcode) =
        slice(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(ares_report, native_report, "whole report at {root:?}");
    assert!(ares_gcode == native_gcode, "whole G-code at {root:?}");
}
