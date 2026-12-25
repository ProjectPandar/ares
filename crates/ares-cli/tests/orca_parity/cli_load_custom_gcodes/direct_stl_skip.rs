use super::{
    OrcaRunner, OsString, Path, Value, artifacts, block_stl, fs, gcode, inventory, json,
    preset_files, result_comparison_bytes, run,
};

const CUSTOM: &str = "M117 Custom layer event";
const TEMPLATE: &str = "M117 Template layer event";
const START: &str = "M117 Preset start";

#[derive(Clone, Copy)]
enum Events {
    None,
    Mixed,
    Retained,
}

#[derive(Clone, Copy)]
enum Skip {
    Omitted,
    Before,
    After,
    True,
    False,
}

#[test]
fn bare_skip_before_slice_removes_only_custom_events() {
    compare(Events::Mixed, Skip::Before);
}

#[test]
fn bare_skip_after_slice_removes_only_custom_events() {
    compare(Events::Mixed, Skip::After);
}

#[test]
fn explicit_true_removes_only_custom_events() {
    compare(Events::Mixed, Skip::True);
}

#[test]
fn explicit_false_preserves_the_custom_event() {
    compare(Events::Mixed, Skip::False);
}

#[test]
fn omitted_skip_preserves_the_custom_event() {
    compare(Events::Mixed, Skip::Omitted);
}

#[test]
fn pause_and_template_work_without_a_custom_event() {
    compare(Events::Retained, Skip::Omitted);
}

#[test]
fn skip_without_an_event_file_preserves_the_preset_script() {
    compare(Events::None, Skip::Before);
}

#[test]
fn no_event_file_or_skip_flag_is_a_control() {
    compare(Events::None, Skip::Omitted);
}

#[test]
fn bare_skip_with_slice_one_removes_only_custom_events() {
    compare_selector("1", Events::Mixed, Skip::Before);
}

fn compare(events: Events, skip: Skip) {
    compare_selector("0", events, skip);
}

fn compare_selector(selector: &str, events: Events, skip: Skip) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("direct-stl-skip-layer-events-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let argv = fixture(&root, selector, events, skip);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let native_cwd = root.join("native/cwd");
    let expected = ["out/", "out/plate_1.gcode", "out/result.json"];
    assert_eq!(inventory(&native_cwd), expected, "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&native_report).unwrap()["return_code"],
        0
    );
    let native_gcode = gcode(&native_cwd);
    let text = std::str::from_utf8(&native_gcode).unwrap();
    let count = |command| text.lines().filter(|line| *line == command).count();
    let keep_custom =
        matches!(events, Events::Mixed) && matches!(skip, Skip::Omitted | Skip::False);
    let with_events = !matches!(events, Events::None);
    assert_eq!(count(CUSTOM), usize::from(keep_custom), "{root:?}");
    assert_eq!(count("M25"), usize::from(with_events), "{root:?}");
    assert_eq!(count(TEMPLATE), usize::from(with_events), "{root:?}");
    assert_eq!(count(START), 1, "{root:?}");

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(inventory(&ares_cwd), expected, "{root:?}");
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_report) == result_comparison_bytes(&native_report),
        "complete report differs: {root:?}"
    );
    assert!(
        gcode(&ares_cwd) == native_gcode,
        "complete G-code differs: {root:?}"
    );
}

fn fixture(root: &Path, selector: &str, events: Events, skip: Skip) -> Vec<OsString> {
    let presets = preset_files(root, "Creality", "Creality Ender-3 0.4 nozzle");
    let mut machine: Value = serde_json::from_slice(&fs::read(&presets[0]).unwrap()).unwrap();
    let start = machine["machine_start_gcode"].as_str().unwrap();
    machine["machine_start_gcode"] = json!(format!("{start}\n{START}"));
    machine["machine_pause_gcode"] = json!("M25");
    machine["template_custom_gcode"] = json!(TEMPLATE);
    fs::write(&presets[0], machine.to_string()).unwrap();
    let stl = root.join("block-0.stl");
    fs::write(&stl, block_stl(108.0)).unwrap();
    let mut argv = ["--debug", "0", "--outputdir", "out", "--arrange", "0"]
        .map(OsString::from)
        .to_vec();
    if matches!(skip, Skip::Before) {
        argv.push("--skip-modified-gcodes".into());
    }
    argv.extend(["--slice", selector].map(OsString::from));
    match skip {
        Skip::After => argv.push("--skip-modified-gcodes".into()),
        Skip::True => argv.push("--skip-modified-gcodes=true".into()),
        Skip::False => argv.push("--skip-modified-gcodes=false".into()),
        _ => {}
    }
    if !matches!(events, Events::None) {
        let mut gcodes = vec![event("PausePrint", 0.6, "Pause")];
        if matches!(events, Events::Mixed) {
            gcodes.push(event("Custom", 1.0, CUSTOM));
        }
        gcodes.push(event("Template", 1.4, ""));
        let file = root.join("events.json");
        fs::write(
            &file,
            json!({"mode":"SingleExtruder","gcodes":gcodes}).to_string(),
        )
        .unwrap();
        argv.extend(["--load-custom-gcodes".into(), file.into_os_string()]);
    }
    argv.extend([
        "--load-settings".into(),
        presets[..2].join(";").into(),
        "--load-filaments".into(),
        presets[2].as_str().into(),
        stl.into_os_string(),
    ]);
    argv
}

fn event(kind: &str, print_z: f64, extra: &str) -> Value {
    json!({"type":kind,"print_z":print_z,"extruder":1,"color":"","extra":extra})
}
