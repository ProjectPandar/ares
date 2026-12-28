use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::{AttemptPlan, AttemptResult, RunConfig, RunError, run_capped};

fn args(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

fn value_after(argv: &[OsString], flag: &str) -> String {
    let index = argv
        .iter()
        .position(|arg| arg == flag)
        .unwrap_or_else(|| panic!("missing {flag}"));
    argv[index + 1].to_string_lossy().into_owned()
}

fn write_file(root: &Path, relative: &str, bytes: &[u8]) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

#[test]
fn relative_outputs_keep_spelling_and_inputs_resolve_canonically() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("cwd");
    fs::create_dir_all(source.join("out")).unwrap();
    fs::create_dir_all(source.join("blocked/out.3mf.tmp")).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    fs::write(source.join("out/keep"), b"keep").unwrap();
    fs::write(source.join("blocked/out.3mf.tmp/marker"), b"marker").unwrap();
    let marker_alias = temp.path().join("marker-alias");
    fs::hard_link(source.join("blocked/out.3mf.tmp/marker"), &marker_alias).unwrap();
    let argv = args(&[
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--export-3mf",
        "archive.3mf",
        "--export-settings",
        "settings.json",
        "--logfile",
        "logs/run.log",
        "--export-stls",
        "meshes",
        "--export-slicedata",
        "cache",
        "--dump-moves",
        "moves.csv",
        "--dump-color-change",
        "colors.json",
        "--dump-move-dynamics",
        "dynamics.json",
        "--export-stl",
        "--min-save",
        "--export-statistics",
        "input.3mf",
    ]);
    let plan_root = temp.path().join("artifact/attempts/attempt-1");
    let plan = AttemptPlan::create(&argv, &source, &plan_root).unwrap();
    assert_eq!(&plan.args[..argv.len() - 1], &argv[..argv.len() - 1]);
    assert_eq!(
        plan.args.last().unwrap().as_os_str(),
        source.join("input.3mf").as_os_str()
    );
    assert!(
        fs::symlink_metadata(plan.cwd.join("input.3mf"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    let blocked = plan.cwd.join("blocked/out.3mf.tmp");
    let blocked_meta = fs::symlink_metadata(&blocked).unwrap();
    assert!(blocked_meta.is_dir() && !blocked_meta.file_type().is_symlink());
    let marker_meta = fs::symlink_metadata(blocked.join("marker")).unwrap();
    assert!(marker_meta.is_file() && !marker_meta.file_type().is_symlink());
    assert!(plan.cwd.starts_with(&plan.root));
    assert!(plan.tmp.starts_with(&plan.root));
    assert!(plan.cwd.is_dir() && plan.tmp.is_dir());
    assert_eq!(fs::read(plan.cwd.join("input.3mf")).unwrap(), b"input");
    assert_eq!(fs::read(plan.cwd.join("out/keep")).unwrap(), b"keep");
    let produced = [
        ("out/plate_1.gcode", b"clean gcode".as_slice()),
        ("result.json", b"clean report".as_slice()),
        ("00000.log", b"default log".as_slice()),
        ("archive.3mf", b"archive".as_slice()),
        ("settings.json", b"settings".as_slice()),
        ("logs/run.log", b"run log".as_slice()),
        ("meshes/obj.stl", b"mesh".as_slice()),
        ("cache/1/obj.json", b"cache".as_slice()),
        ("moves.csv", b"moves".as_slice()),
        ("colors.json", b"colors".as_slice()),
        ("dynamics.json", b"dynamics".as_slice()),
        ("stl/obj.stl", b"stl".as_slice()),
    ];
    for (relative, bytes) in produced {
        write_file(&plan.cwd, relative, bytes);
    }
    let sandbox_cwd = plan.cwd.clone();
    plan.materialize().unwrap();
    for (relative, bytes) in produced {
        assert_eq!(
            fs::read(source.join(relative)).unwrap(),
            bytes,
            "{relative}"
        );
    }
    assert_eq!(fs::read(source.join("input.3mf")).unwrap(), b"input");
    assert_eq!(fs::read(source.join("out/keep")).unwrap(), b"keep");
    fs::write(&marker_alias, b"touched").unwrap();
    assert_eq!(
        fs::read(source.join("blocked/out.3mf.tmp/marker")).unwrap(),
        b"touched"
    );
    assert!(!sandbox_cwd.join("out/plate_1.gcode").exists());
}

#[test]
fn absolute_and_escaping_outputs_are_rewritten_and_materialized() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("work/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    let abs_out = temp.path().join("abs/out");
    let abs_log = temp.path().join("abs/logs/run.log");
    fs::create_dir_all(&abs_out).unwrap();
    fs::create_dir_all(abs_log.parent().unwrap()).unwrap();
    fs::write(abs_out.join("keep"), b"keep").unwrap();
    let abs_keep_alias = temp.path().join("abs-keep-alias");
    fs::hard_link(abs_out.join("keep"), &abs_keep_alias).unwrap();
    let argv = vec![
        OsString::from("--outputdir"),
        abs_out.clone().into_os_string(),
        OsString::from("--logfile"),
        abs_log.clone().into_os_string(),
        OsString::from("--slice"),
        OsString::from("1"),
        OsString::from("input.3mf"),
    ];
    let plan_root = temp.path().join("artifact/attempts/attempt-1");
    let plan = AttemptPlan::create(&argv, &source, &plan_root).unwrap();
    assert_ne!(plan.args, argv);
    assert_eq!(
        plan.args.last().unwrap().as_os_str(),
        source.join("input.3mf").as_os_str()
    );
    let new_out = PathBuf::from(value_after(&plan.args, "--outputdir"));
    let new_log = PathBuf::from(value_after(&plan.args, "--logfile"));
    assert_ne!(new_out, abs_out);
    assert_ne!(new_log, abs_log);
    assert!(new_out.starts_with(&plan.root), "{new_out:?}");
    assert!(new_log.starts_with(&plan.root), "{new_log:?}");
    write_file(&new_out, "plate_1.gcode", b"clean abs");
    write_file(Path::new(&new_log).parent().unwrap(), "run.log", b"abs log");
    plan.materialize().unwrap();
    assert_eq!(
        fs::read(abs_out.join("plate_1.gcode")).unwrap(),
        b"clean abs"
    );
    assert_eq!(fs::read(abs_out.join("keep")).unwrap(), b"keep");
    fs::write(&abs_keep_alias, b"touched").unwrap();
    assert_eq!(fs::read(abs_out.join("keep")).unwrap(), b"touched");
    assert_eq!(fs::read(&abs_log).unwrap(), b"abs log");
    assert_eq!(fs::read(source.join("input.3mf")).unwrap(), b"input");

    let source2 = temp.path().join("work2/cwd");
    fs::create_dir_all(&source2).unwrap();
    fs::write(source2.join("input.3mf"), b"input").unwrap();
    let argv2 = args(&["--logfile", "../escaped.log", "--slice", "1", "input.3mf"]);
    let plan2 = AttemptPlan::create(
        &argv2,
        &source2,
        &temp.path().join("artifact/attempts-neg/attempt-1"),
    )
    .unwrap();
    let new_log2 = PathBuf::from(value_after(&plan2.args, "--logfile"));
    assert_eq!(
        plan2.args.last().unwrap().as_os_str(),
        source2.join("input.3mf").as_os_str()
    );
    assert_ne!(new_log2, PathBuf::from("../escaped.log"));
    assert!(new_log2.is_absolute() && new_log2.starts_with(&plan2.root));
    write_file(
        new_log2.parent().unwrap(),
        &new_log2.file_name().unwrap().to_string_lossy(),
        b"escaped",
    );
    plan2.materialize().unwrap();
    assert_eq!(
        fs::read(source2.parent().unwrap().join("escaped.log")).unwrap(),
        b"escaped"
    );
    assert_eq!(fs::read(source2.join("input.3mf")).unwrap(), b"input");

    let argv3 = args(&["--export-settings", "-", "input.3mf"]);
    let plan3 = AttemptPlan::create(
        &argv3,
        &source2,
        &temp.path().join("artifact/attempts-stdout/attempt-1"),
    )
    .unwrap();
    assert_eq!(&plan3.args[..2], &argv3[..2]);
    assert_eq!(
        plan3.args.last().unwrap().as_os_str(),
        source2.join("input.3mf").as_os_str()
    );
    plan3.materialize().unwrap();
    assert!(!source2.join("-").exists());
}

#[test]
fn unsupported_output_flags_fail_loudly() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    let cases: [(&str, &[&str]); 4] = [
        ("--output", &["--output", "g.gcode"]),
        ("-o", &["-o", "g.gcode"]),
        ("--pipe", &["--pipe", "p"]),
        ("--dump-other", &["--dump-other", "x"]),
    ];
    for (index, (flag, extra)) in cases.iter().enumerate() {
        let mut argv: Vec<OsString> = extra.iter().map(|item| OsString::from(*item)).collect();
        argv.push(OsString::from("input.3mf"));
        let root = temp.path().join(format!("artifact/plan-{index}/attempt-1"));
        let error = match AttemptPlan::create(&argv, &source, &root) {
            Ok(_) => panic!("{flag} must fail loudly"),
            Err(error) => error,
        };
        assert!(error.contains(flag), "{error}");
    }
    let artifact = temp.path().join("artifact/run");
    fs::create_dir_all(&artifact).unwrap();
    let argv = args(&["--output", "g.gcode", "input.3mf"]);
    let config = RunConfig {
        artifact_dir: &artifact,
        source_cwd: &source,
        args: &argv,
        test: "suite::plan_tests::unsupported",
        lane: "official",
    };
    let mut called = false;
    let result = run_capped(&config, |_, _| {
        called = true;
        AttemptResult {
            value: (),
            pid: 0,
            signal: None,
            exit_code: Some(0),
            stdout: Vec::new(),
            stderr: Vec::new(),
        }
    });
    match result {
        Err(RunError::Setup { attempt, detail }) => {
            assert_eq!(attempt, 1);
            assert!(detail.contains("--output"), "{detail}");
        }
        other => panic!("expected setup error, got {other:?}"),
    }
    assert!(!called);
}

#[test]
fn export_obj_and_amf_outputs_are_mapped() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    for flag in ["--export-obj", "--export-amf"] {
        let argv = args(&[flag, "mesh.out", "input.3mf"]);
        let root = temp.path().join(format!(
            "artifact-{}/attempt-1",
            flag.trim_start_matches('-')
        ));
        let plan = AttemptPlan::create(&argv, &source, &root).unwrap();
        assert_eq!(value_after(&plan.args, flag), "mesh.out");
        write_file(&plan.cwd, "mesh.out", b"mapped");
        plan.materialize().unwrap();
        assert_eq!(fs::read(source.join("mesh.out")).unwrap(), b"mapped");
        fs::remove_file(source.join("mesh.out")).unwrap();
    }
}

#[test]
fn escaping_relative_input_resolves_to_canonical_path() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("scene/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(temp.path().join("scene/input.3mf"), b"escaped input").unwrap();
    let argv = args(&["--slice", "1", "--outputdir", "out", "../input.3mf"]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    assert_eq!(&plan.args[..argv.len() - 1], &argv[..argv.len() - 1]);
    let resolved = temp.path().join("scene/input.3mf");
    assert_eq!(plan.args.last().unwrap().as_os_str(), resolved.as_os_str());
    assert_eq!(fs::read(&resolved).unwrap(), b"escaped input");
    assert!(fs::symlink_metadata(plan.cwd.join("../input.3mf")).is_err());
    write_file(&plan.cwd, "out/plate_1.gcode", b"ok");
    plan.materialize().unwrap();
    assert_eq!(fs::read(source.join("out/plate_1.gcode")).unwrap(), b"ok");
    assert_eq!(
        fs::read(temp.path().join("scene/input.3mf")).unwrap(),
        b"escaped input"
    );
}

#[test]
fn assemble_bool_does_not_swallow_arrange_value() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    let argv = args(&["--assemble", "--arrange", "0", "input.3mf"]);
    let root = temp.path().join("artifact/attempts/attempt-1");
    let plan = AttemptPlan::create(&argv, &source, &root).unwrap();
    assert_eq!(&plan.args[..3], &argv[..3]);
    assert_eq!(
        plan.args[3].as_os_str(),
        source.join("input.3mf").as_os_str()
    );
}

#[test]
fn output_colliding_with_input_is_copied_not_symlinked() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input baseline").unwrap();
    let argv = args(&["--export-3mf", "input.3mf", "input.3mf"]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    assert_eq!(value_after(&plan.args, "--export-3mf"), "input.3mf");
    assert_eq!(
        plan.args.last().unwrap().as_os_str(),
        source.join("input.3mf").as_os_str()
    );
    assert_ne!(plan.args, argv);
    let sandbox_input = plan.cwd.join("input.3mf");
    assert!(
        !fs::symlink_metadata(&sandbox_input)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    fs::write(&sandbox_input, b"new archive").unwrap();
    assert_eq!(
        fs::read(source.join("input.3mf")).unwrap(),
        b"input baseline"
    );
    plan.materialize().unwrap();
    assert_eq!(fs::read(source.join("input.3mf")).unwrap(), b"new archive");
}

#[test]
fn whole_attempt_cwd_entries_are_promoted() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("cwd");
    fs::create_dir_all(source.join("out")).unwrap();
    fs::create_dir_all(source.join("keep")).unwrap();
    fs::write(source.join("out/stale"), b"stale").unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    fs::write(source.join("obsolete.txt"), b"old").unwrap();
    fs::write(source.join("keep/unchanged.txt"), b"unchanged").unwrap();
    let argv = args(&["--slice", "1", "--outputdir", "out", "--datadir", "data"]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    fs::create_dir(plan.cwd.join("data")).unwrap();
    fs::write(plan.cwd.join("extra.txt"), b"native created").unwrap();
    write_file(&plan.cwd, "nested/deep/file.bin", b"deep");
    fs::remove_file(plan.cwd.join("out/stale")).unwrap();
    fs::remove_file(plan.cwd.join("obsolete.txt")).unwrap();
    write_file(&plan.cwd, "out/plate_1.gcode", b"clean gcode");
    plan.materialize().unwrap();
    assert!(source.join("data").is_dir());
    assert_eq!(fs::read_dir(source.join("data")).unwrap().count(), 0);
    assert_eq!(
        fs::read(source.join("extra.txt")).unwrap(),
        b"native created"
    );
    assert_eq!(
        fs::read(source.join("nested/deep/file.bin")).unwrap(),
        b"deep"
    );
    assert_eq!(
        fs::read(source.join("out/plate_1.gcode")).unwrap(),
        b"clean gcode"
    );
    assert!(!source.join("out/stale").exists());
    assert!(!source.join("obsolete.txt").exists());
    assert_eq!(
        fs::read(source.join("keep/unchanged.txt")).unwrap(),
        b"unchanged"
    );
    assert_eq!(fs::read(source.join("input.3mf")).unwrap(), b"input");
}

#[path = "native_cleanup_attempt_option_tests.rs"]
mod option_tests;
