use super::*;

#[test]
fn omitted_id_with_one_preset_matches_native() {
    compare_success(None, false);
}

#[test]
fn omitted_id_with_two_presets_matches_native() {
    compare_success(None, true);
}

#[test]
fn id_zero_uses_the_default_slot_like_native() {
    compare_success(Some("0"), false);
}

#[test]
fn id_one_selects_the_first_slot_like_native() {
    compare_success(Some("1"), false);
}

#[test]
fn id_two_selects_the_second_slot_like_native() {
    compare_success(Some("2"), true);
}

#[test]
fn id_count_must_match_input_count_like_native() {
    compare_rejection("1,1", true);
}

#[test]
fn id_requires_a_loaded_filament_list_like_native() {
    compare_rejection("1", false);
}

#[test]
fn id_above_loaded_filament_count_is_rejected_like_native() {
    compare_rejection("2", true);
}

fn fixture() -> Option<(OrcaRunner, std::path::PathBuf)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = tempfile::Builder::new()
        .prefix("direct-stl-filament-ids-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    Some((runner, root))
}

fn filament_arg_index(argv: &[OsString]) -> usize {
    argv.iter()
        .position(|arg| arg == "--load-filaments")
        .unwrap()
}

fn compare_success(id: Option<&str>, two_presets: bool) {
    let Some((runner, root)) = fixture() else {
        return;
    };
    let args = fixture_arguments(&root, "0");
    let with_presets = |mut argv: Vec<OsString>| {
        if two_presets {
            let index = filament_arg_index(&argv) + 1;
            let second = root.join("second-filament.json");
            fs::copy(&argv[index], &second).unwrap();
            argv[index].push(";");
            argv[index].push(second);
        }
        argv
    };
    let flags = id.map(|id| ["--load-filament-ids", id]);
    let argv = with_presets(args(flags.as_ref().map_or(&[], |flags| flags.as_slice())));
    let (native_report, native_gcode) = slice(runner.bin(), &root, "native", &argv);
    let slot = if id == Some("2") { 2 } else { 1 };
    assert!(
        std::str::from_utf8(&native_gcode)
            .unwrap()
            .lines()
            .any(|line| line == format!("; filament: {slot}"))
    );
    if matches!(id, Some("0" | "1")) {
        let control = slice(runner.bin(), &root, "native-control", &args(&[]));
        assert_eq!(native_report, control.0, "{root:?}");
        assert!(
            native_gcode == control.1,
            "default-slot control at {root:?}"
        );
    }
    let (ares_report, ares_gcode) =
        slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares_report, native_report, "normalized report at {root:?}");
    assert!(
        ares_gcode == native_gcode,
        "complete ordered G-code differs at {root:?}"
    );
}

fn compare_rejection(id: &str, load_filaments: bool) {
    let Some((runner, root)) = fixture() else {
        return;
    };
    let mut argv = fixture_arguments(&root, "0")(&["--load-filament-ids", id]);
    if !load_filaments {
        let index = filament_arg_index(&argv);
        argv.drain(index..index + 2);
    }
    let failure = |bin: &Path, engine: &str| {
        let output = run(bin, &root, engine, &argv);
        assert_eq!(
            output.status.code(),
            Some(254),
            "{engine} at {root:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let out = root.join(engine).join("cwd/out");
        assert_eq!(inventory(&out), ["result.json"], "{out:?}");
        let mut report: Value =
            serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
        assert_eq!(report["return_code"], -2);
        assert_eq!(report["plate_index"], 0);
        assert_eq!(report["error_string"], "Invalid parameters to the slicer.");
        // OrcaSlicer.cpp:258–259 leaves the timing fields uninitialized on early exits.
        let fields = report.as_object_mut().unwrap();
        fields.remove("prepare_time");
        fields.remove("export_time");
        report
    };
    let native = failure(runner.bin(), "native");
    assert_eq!(
        failure(Path::new(env!("CARGO_BIN_EXE_ares")), "ares"),
        native,
        "{root:?}"
    );
}
