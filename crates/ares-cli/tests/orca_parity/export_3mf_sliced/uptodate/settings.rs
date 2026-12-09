use super::*;

const PROCESS: &[&str] = &["--uptodate-settings", "process-refresh.json"];

#[test]
fn omission_keeps_saved_walls() {
    run(&[], Ok((2, "1.27")));
}

#[test]
fn inactive_settings_list_keeps_saved_walls() {
    run(PROCESS, Ok((2, "1.27")));
}

#[test]
fn bare_uptodate_keeps_saved_wall_count() {
    run(&["--uptodate"], Ok((2, "1.27")));
}

#[test]
fn flat_process_refreshes_walls() {
    run(&[&["--uptodate"], PROCESS].concat(), Ok((3, "1.27")));
}

#[test]
fn flat_process_and_filament_refresh_together() {
    run(&[&["--uptodate"], PROCESS, FLAT].concat(), Ok((3, "1.67")));
}

#[test]
fn wrong_process_name_rejects_before_export() {
    run(
        &["--uptodate", "--uptodate-settings", "wrong-process.json"],
        Err(-5),
    );
}

fn run(flags: &[&str], expected: Result<(u32, &str), i32>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    write_saved_input(&runner, &source);
    let mut process: Value =
        serde_json::from_slice(&fs::read(source.join("process.json")).unwrap()).unwrap();
    assert_eq!(process["wall_loops"], "2");
    process["wall_loops"] = json!("3");
    let matching = serde_json::to_vec(&process).unwrap();
    process["name"] = json!("unmatched process probe");
    let mismatched = serde_json::to_vec(&process).unwrap();
    let filament = flat_filament(&source);
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for cwd in [&native, &ares] {
        fs::create_dir_all(cwd).unwrap();
        fs::copy(source.join("saved.3mf"), cwd.join("saved.3mf")).unwrap();
        fs::write(cwd.join("process-refresh.json"), &matching).unwrap();
        fs::write(cwd.join("wrong-process.json"), &mismatched).unwrap();
        fs::write(cwd.join("refresh.json"), &filament).unwrap();
    }
    let argv = [
        ["--debug", "0", "--slice", "1", "--export-3mf", ARCHIVE].as_slice(),
        flags,
        &["saved.3mf"],
    ]
    .concat();
    let native_exit = invoke(runner.bin(), &native, &argv);
    assert_outcome(&native, native_exit, expected);
    let ares_exit = invoke(&installed_ares(root), &ares, &argv);
    assert_outcome(&ares, ares_exit, expected);
    assert_eq!(report(&native), report(&ares), "{root:?}");
    if expected.is_ok() {
        compare_sliced_archives(&native.join(ARCHIVE), &ares.join(ARCHIVE));
    }
}

fn assert_outcome(cwd: &Path, exit: Option<i32>, expected: Result<(u32, &str), i32>) {
    let archive = cwd.join(ARCHIVE);
    let (walls, density) = match expected {
        Ok(values) => {
            assert_eq!(exit, Some(0), "saved sliced export in {cwd:?}");
            values
        }
        Err(code) => {
            assert_eq!(exit, Some(256 + code), "wrong process name in {cwd:?}");
            assert!(!archive.exists(), "unexpected archive {archive:?}");
            let result: Value = serde_json::from_slice(&report(cwd)).unwrap();
            assert_eq!(result["return_code"], code, "{cwd:?}");
            return;
        }
    };
    let members = read_members(&archive);
    let member = |name| {
        &members
            .iter()
            .find(|entry| entry.name == name)
            .unwrap()
            .bytes
    };
    let settings: Value =
        serde_json::from_slice(member("Metadata/project_settings.config")).unwrap();
    assert_eq!(
        settings["wall_loops"],
        walls.to_string(),
        "wall_loops in {archive:?}"
    );
    assert_eq!(
        settings["filament_density"],
        json!([density]),
        "{archive:?}"
    );
    let gcode = std::str::from_utf8(member(GCODE)).unwrap();
    for line in [
        format!("; wall_loops = {walls}"),
        format!("; filament_density = {density}"),
    ] {
        assert!(
            gcode.lines().any(|actual| actual == line),
            "missing {line:?} in {archive:?}"
        );
    }
    let result: Value = serde_json::from_slice(&report(cwd)).unwrap();
    assert_eq!(result["wall_loops"], walls, "result.json in {cwd:?}");
}
