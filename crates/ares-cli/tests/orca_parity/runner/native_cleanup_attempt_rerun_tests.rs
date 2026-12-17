use super::native_cleanup_abort::AttemptPlan;
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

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
fn positional_artifact_equal_source_cwd_does_not_mirror_attempt_root() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("native");
    write_file(&source, "input.3mf", b"input");
    write_file(
        &source,
        "cmd/attempts/attempt-1/work/d/d/d/cwd/stale",
        b"stale",
    );
    let argv = args(&["--slice", "1", "--outputdir", "out", "input.3mf"]);
    let root = source.join("attempts/attempt-1");
    let plan = AttemptPlan::create(&argv, &source, &root).unwrap();
    assert_eq!(
        plan.args.last().unwrap().as_os_str(),
        source.join("input.3mf").as_os_str()
    );
    assert!(!plan.cwd.join("attempts").exists());
    assert!(!plan.cwd.join("cmd").join("attempts").exists());
    assert_eq!(fs::read_dir(plan.cwd.join("cmd")).unwrap().count(), 0);
    assert_eq!(fs::read(plan.cwd.join("input.3mf")).unwrap(), b"input");
    write_file(&plan.cwd, "out/plate_1.gcode", b"clean");
    plan.materialize().unwrap();
    assert_eq!(
        fs::read(source.join("out/plate_1.gcode")).unwrap(),
        b"clean"
    );
    assert_eq!(
        fs::read(source.join("cmd/attempts/attempt-1/work/d/d/d/cwd/stale")).unwrap(),
        b"stale"
    );
}

#[test]
fn outputdir_equal_to_cwd_is_accepted_and_promoted() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("dot/cwd");
    write_file(&source, "input.3mf", b"input");
    let argv = args(&["--slice", "1", "--outputdir", ".", "input.3mf"]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    assert_eq!(value_after(&plan.args, "--outputdir"), ".");
    write_file(&plan.cwd, "plate_1.gcode", b"dot gcode");
    write_file(&plan.cwd, "result.json", b"dot report");
    let sandbox = plan.cwd.clone();
    plan.materialize().unwrap();
    assert_eq!(
        fs::read(source.join("plate_1.gcode")).unwrap(),
        b"dot gcode"
    );
    assert_eq!(fs::read(source.join("result.json")).unwrap(), b"dot report");
    assert!(!sandbox.join("plate_1.gcode").exists());

    let inline_source = temp.path().join("inline/cwd");
    write_file(&inline_source, "input.3mf", b"input");
    let inline = AttemptPlan::create(
        &args(&["--outputdir=.", "input.3mf"]),
        &inline_source,
        &temp.path().join("artifact-inline/attempts/attempt-1"),
    )
    .unwrap();
    assert_eq!(inline.args[0].as_os_str(), "--outputdir=.");
    write_file(&inline.cwd, "result.json", b"inline report");
    inline.materialize().unwrap();
    assert_eq!(
        fs::read(inline_source.join("result.json")).unwrap(),
        b"inline report"
    );

    let abs_source = temp.path().join("absolute/cwd");
    write_file(&abs_source, "input.3mf", b"input");
    let abs_argv = vec![
        OsString::from("--slice"),
        OsString::from("1"),
        OsString::from("--outputdir"),
        abs_source.clone().into_os_string(),
        OsString::from("input.3mf"),
    ];
    let abs = AttemptPlan::create(
        &abs_argv,
        &abs_source,
        &temp.path().join("artifact-abs/attempts/attempt-1"),
    )
    .unwrap();
    assert_ne!(abs.args, abs_argv);
    assert_eq!(
        PathBuf::from(value_after(&abs.args, "--outputdir")),
        abs.cwd
    );
    write_file(&abs.cwd, "plate_1.gcode", b"abs gcode");
    write_file(&abs.cwd, "result.json", b"abs report");
    let abs_sandbox = abs.cwd.clone();
    abs.materialize().unwrap();
    assert_eq!(
        fs::read(abs_source.join("plate_1.gcode")).unwrap(),
        b"abs gcode"
    );
    assert_eq!(
        fs::read(abs_source.join("result.json")).unwrap(),
        b"abs report"
    );
    assert!(!abs_sandbox.join("plate_1.gcode").exists());
}

#[test]
fn other_output_flags_equal_to_cwd_are_accepted_and_promoted() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("flags/cwd");
    write_file(&source, "input.3mf", b"input");
    let argv = args(&[
        "--slice",
        "1",
        "--export-stls",
        ".",
        "--logfile",
        ".",
        "input.3mf",
    ]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    assert_eq!(value_after(&plan.args, "--export-stls"), ".");
    assert_eq!(value_after(&plan.args, "--logfile"), ".");
    write_file(&plan.cwd, "mesh.stl", b"mesh");
    write_file(&plan.cwd, "result.json", b"report");
    let sandbox = plan.cwd.clone();
    plan.materialize().unwrap();
    assert_eq!(fs::read(source.join("mesh.stl")).unwrap(), b"mesh");
    assert_eq!(fs::read(source.join("result.json")).unwrap(), b"report");
    assert!(!sandbox.join("mesh.stl").exists());

    let inline_source = temp.path().join("inline/cwd");
    write_file(&inline_source, "input.3mf", b"input");
    let inline = AttemptPlan::create(
        &args(&["--export-3mf=.", "input.3mf"]),
        &inline_source,
        &temp.path().join("artifact-inline/attempts/attempt-1"),
    )
    .unwrap();
    assert_eq!(inline.args[0].as_os_str(), "--export-3mf=.");
    write_file(&inline.cwd, "result.json", b"inline report");
    inline.materialize().unwrap();
    assert_eq!(
        fs::read(inline_source.join("result.json")).unwrap(),
        b"inline report"
    );

    let abs_source = temp.path().join("absolute/cwd");
    write_file(&abs_source, "input.3mf", b"input");
    let abs_argv = vec![
        OsString::from("--slice"),
        OsString::from("1"),
        OsString::from("--export-stls"),
        abs_source.clone().into_os_string(),
        OsString::from("input.3mf"),
    ];
    let abs = AttemptPlan::create(
        &abs_argv,
        &abs_source,
        &temp.path().join("artifact-abs/attempts/attempt-1"),
    )
    .unwrap();
    assert_ne!(abs.args, abs_argv);
    assert_eq!(
        PathBuf::from(value_after(&abs.args, "--export-stls")),
        abs.cwd
    );
    write_file(&abs.cwd, "mesh.stl", b"abs mesh");
    let abs_sandbox = abs.cwd.clone();
    abs.materialize().unwrap();
    assert_eq!(fs::read(abs_source.join("mesh.stl")).unwrap(), b"abs mesh");
    assert!(!abs_sandbox.join("mesh.stl").exists());
}

#[test]
fn positional_mode_and_non_path_tokens_are_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("cwd");
    write_file(&source, "input.3mf", b"input");
    write_file(&source, "model", b"model");
    let argv = args(&[
        "mask:30",
        "project",
        "geometry",
        "process",
        "slice",
        "not-a-path",
        "model",
        "input.3mf",
    ]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    let expected = vec![
        OsString::from("mask:30"),
        OsString::from("project"),
        OsString::from("geometry"),
        OsString::from("process"),
        OsString::from("slice"),
        OsString::from("not-a-path"),
        source.join("model").into_os_string(),
        source.join("input.3mf").into_os_string(),
    ];
    assert_eq!(plan.args, expected);
}

#[test]
fn nested_attempt_trees_and_cache_traces_are_never_mirrored() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("cwd");
    write_file(&source, "input.3mf", b"input");
    write_file(&source, "out/keep", b"keep");
    write_file(
        &source,
        "out/attempts/attempt-1/work/d/d/d/cwd/stale",
        b"stale",
    );
    write_file(&source, "cache-command-top/cache.json", b"{}");
    write_file(&source, "out/cache-command-nested/cache.json", b"{}");
    let argv = args(&["--outputdir", "out", "input.3mf"]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    assert!(!plan.cwd.join("out/attempts").exists());
    assert!(!plan.cwd.join("cache-command-top").exists());
    assert!(!plan.cwd.join("out/cache-command-nested").exists());
    assert_eq!(fs::read(plan.cwd.join("out/keep")).unwrap(), b"keep");
    plan.materialize().unwrap();
    assert_eq!(
        fs::read(source.join("out/attempts/attempt-1/work/d/d/d/cwd/stale")).unwrap(),
        b"stale"
    );

    let abs_out = temp.path().join("abs_out");
    write_file(&abs_out, "keep", b"keep");
    write_file(
        &abs_out,
        "attempts/attempt-1/work/d/d/d/cwd/stale",
        b"stale",
    );
    write_file(&abs_out, "cache-command-redirect/cache.json", b"{}");
    let abs_argv = vec![
        OsString::from("--outputdir"),
        abs_out.clone().into_os_string(),
        OsString::from("input.3mf"),
    ];
    let abs_plan = AttemptPlan::create(
        &abs_argv,
        &source,
        &temp.path().join("artifact-abs/attempts/attempt-1"),
    )
    .unwrap();
    let redirected = PathBuf::from(value_after(&abs_plan.args, "--outputdir"));
    assert_ne!(redirected, abs_out);
    assert_eq!(fs::read(redirected.join("keep")).unwrap(), b"keep");
    assert!(!redirected.join("attempts").exists());
    assert!(!redirected.join("cache-command-redirect").exists());
}

#[cfg(unix)]
mod non_native {
    use super::super::{
        command::{self, Limits},
        stages::Stage,
    };
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        path::{Path, PathBuf},
        time::Duration,
    };

    fn script(temp: &Path) -> PathBuf {
        let path = temp.join("helper.sh");
        fs::write(
            &path,
            "#!/bin/sh\nif [ -n \"${OBSERVED_CWD:-}\" ]; then printf '%s\\n' \"$PWD\" > \"$OBSERVED_CWD\"; fi\nprintf 'cwd=%s\\n' \"$PWD\"\nprintf 'arg=%s\\n' \"$@\"\n",
        )
        .unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).unwrap();
        path
    }

    fn run(work: &Path, helper: &Path, argv: &[&str], observed: &Path) -> PathBuf {
        let observed = observed.to_string_lossy().into_owned();
        command::run_recorded(
            helper,
            argv.iter().map(|arg| (*arg).to_owned()),
            &[("OBSERVED_CWD", observed.as_str())],
            Limits {
                stage: Stage::Slice,
                work,
                timeout: Duration::from_secs(10),
            },
        )
        .unwrap()
    }

    fn assert_cwd(observed: &Path, work: &Path) {
        let recorded = fs::read_to_string(observed).unwrap();
        let recorded = PathBuf::from(recorded.trim());
        assert_eq!(
            fs::canonicalize(recorded).unwrap(),
            fs::canonicalize(work).unwrap()
        );
    }

    #[test]
    fn non_native_helper_runs_in_canonical_working_directory() {
        let temp = tempfile::tempdir().unwrap();
        let work = temp.path().join("work");
        fs::create_dir_all(&work).unwrap();
        let helper = script(temp.path());
        let observed = temp.path().join("observed");
        let directory = run(&work, &helper, &["input.3mf"], &observed);
        assert_cwd(&observed, &work);
        assert!(!directory.join("attempts").exists());
        assert!(directory.join("stdout.bin").is_file());
        assert!(directory.join("status.json").is_file());
        assert!(directory.join("lifecycle.json").is_file());
        let stdout = fs::read_to_string(directory.join("stdout.bin")).unwrap();
        assert!(stdout.contains("arg=input.3mf\n"), "{stdout}");
    }

    #[test]
    fn non_native_helper_with_output_flags_executes_directly() {
        let temp = tempfile::tempdir().unwrap();
        let helper = script(temp.path());
        let cases = [
            (["-o", "result.gcode", "input.3mf"], "-o"),
            (["--outputdir", ".", "input.3mf"], "--outputdir"),
        ];
        for (index, (argv, flag)) in cases.into_iter().enumerate() {
            let work = temp.path().join(format!("work-{index}"));
            fs::create_dir_all(&work).unwrap();
            let observed = temp.path().join(format!("observed-{index}"));
            let directory = run(&work, &helper, &argv[..], &observed);
            assert_cwd(&observed, &work);
            assert!(!directory.join("attempts").exists());
            let stdout = fs::read_to_string(directory.join("stdout.bin")).unwrap();
            let flag_line = format!("arg={flag}\n");
            assert!(stdout.contains(flag_line.as_str()), "{stdout}");
            assert!(stdout.contains("arg=input.3mf\n"), "{stdout}");
        }
    }
}
