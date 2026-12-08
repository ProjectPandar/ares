use super::direct_stl_repeated_load_filaments::write_distinct_filaments;
use super::{OrcaRunner, OsString, Path, fixture_inputs, fs, inventory, run, slice};

pub(super) fn compare(actions: &[&str], key: &str, value: &str, dirty: &str, expected: &[&str]) {
    compare_footer(actions, key, Some(value), dirty, expected);
}

pub(super) fn compare_footer(
    actions: &[&str],
    key: &str,
    value: Option<&str>,
    dirty: &str,
    expected: &[&str],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament, input) = fixture_inputs(root);
    let files = write_distinct_filaments(root, &filament);
    let filaments = format!("{};{}", files[0].display(), files[1].display());
    let argv = [
        "--debug",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
        "--load-filament-ids",
        "2",
    ]
    .into_iter()
    .chain(actions.iter().copied())
    .map(OsString::from)
    .chain([input.into_os_string()])
    .collect::<Vec<_>>();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let (native_report, native_gcode) = slice(runner.bin(), root, "native", &argv);
    let text = std::str::from_utf8(&native_gcode).unwrap();
    let prefix = format!("; {key} = ");
    let actual = text.lines().find_map(|line| line.strip_prefix(&prefix));
    assert_eq!(actual, value, "{key} footer at {root:?}");
    let dirty = format!("; different_settings_to_system = {dirty}");
    for line in ["; filament: 2", "; W9 active filament B", &dirty]
        .into_iter()
        .chain(expected.iter().copied())
    {
        assert!(
            text.lines().any(|actual| actual == line),
            "{line} at {root:?}"
        );
    }
    let (ares_report, ares_gcode) =
        slice(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(ares_report, native_report, "whole report at {root:?}");
    assert!(ares_gcode == native_gcode, "whole G-code at {root:?}");
}

pub(super) fn rejects(actions: &[&str], diagnostic: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let argv = [
        "--outputdir",
        "out",
        "--arrange",
        "0",
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "filament.json",
    ]
    .into_iter()
    .chain(actions.iter().copied())
    .map(OsString::from)
    .collect::<Vec<_>>();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let result = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(result.status.code(), Some(2), "setup rejection at {root:?}");
    assert!(inventory(&root.join("ares/cwd/out")).is_empty(), "{root:?}");
    assert!(!root.join("ares/cwd/untouched").exists(), "{root:?}");
    if let Some(diagnostic) = diagnostic {
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains(diagnostic),
            "expected {diagnostic:?}, got {stderr:?} at {root:?}"
        );
    }
}
