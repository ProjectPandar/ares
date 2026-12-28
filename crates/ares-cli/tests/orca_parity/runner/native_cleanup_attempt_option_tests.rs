use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Component, PathBuf},
};

use super::super::AttemptPlan;

fn args(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

fn value_after(argv: &[OsString], flag: &str) -> String {
    argv.iter()
        .position(|arg| arg == OsStr::new(flag))
        .and_then(|index| argv.get(index + 1))
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn escaping_option_values_are_mirrored_without_rewriting_argv() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("scene/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    fs::write(temp.path().join("scene/machine.json"), b"machine").unwrap();
    fs::write(temp.path().join("scene/process.json"), b"process").unwrap();
    fs::write(temp.path().join("scene/filament.json"), b"filament").unwrap();
    fs::write(temp.path().join("scene/assemblies.json"), b"assemblies").unwrap();
    let input = source.join("input.3mf");
    let argv = args(&[
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--load-settings",
        "../machine.json;../process.json",
        "--load-filaments=../filament.json",
        "--uptodate-settings=../machine.json;../process.json",
        "--uptodate-filaments",
        "../missing.json",
        "--load-assemble-list",
        ";../assemblies.json",
        input.to_str().unwrap(),
    ]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    assert_eq!(plan.args, argv);
    assert_eq!(
        fs::read(plan.cwd.join("../machine.json")).unwrap(),
        b"machine"
    );
    assert_eq!(
        fs::read(plan.cwd.join("../process.json")).unwrap(),
        b"process"
    );
    assert_eq!(
        fs::read(plan.cwd.join("../filament.json")).unwrap(),
        b"filament"
    );
    assert_eq!(
        fs::read(plan.cwd.join("../assemblies.json")).unwrap(),
        b"assemblies"
    );
    assert!(fs::symlink_metadata(plan.cwd.join("../missing.json")).is_err());
}

#[test]
fn inline_option_parent_components_expand_attempt_padding() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("a/b/c/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    fs::write(temp.path().join("outside.json"), b"outside").unwrap();
    let input = source.join("input.3mf");
    let argv = args(&[
        "--slice",
        "1",
        "--load-settings=../../../../outside.json",
        input.to_str().unwrap(),
    ]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    assert_eq!(plan.args, argv);
    assert_eq!(
        fs::read(plan.cwd.join("../../../../outside.json")).unwrap(),
        b"outside"
    );
    let depth = plan
        .cwd
        .strip_prefix(&plan.root)
        .unwrap()
        .components()
        .filter(|component| *component == Component::Normal(OsStr::new("d")))
        .count();
    assert_eq!(depth, 5);
}

#[test]
fn escaping_output_value_is_not_mirrored_as_input() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("scene/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    fs::write(temp.path().join("scene/escaped.log"), b"old log").unwrap();
    let input = source.join("input.3mf");
    let argv = args(&[
        "--slice",
        "1",
        "--logfile",
        "../escaped.log",
        input.to_str().unwrap(),
    ]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    assert_ne!(plan.args, argv);
    assert!(fs::symlink_metadata(plan.cwd.join("../escaped.log")).is_err());
    assert!(fs::symlink_metadata(temp.path().join("scene/escaped.log")).is_ok());
}

#[test]
fn export_slicedata_directory_is_materialized_from_sandbox() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("scene/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    let argv = args(&["--slice", "1", "--export-slicedata", "data", "input.3mf"]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    assert_eq!(&plan.args[..4], &argv[..4]);
    assert_eq!(
        plan.args.last().unwrap().as_os_str(),
        source.join("input.3mf").as_os_str()
    );
    let entry = plan.cwd.join("data/1/obj.json");
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    fs::write(&entry, b"cache").unwrap();
    plan.materialize().unwrap();
    assert_eq!(fs::read(source.join("data/1/obj.json")).unwrap(), b"cache");
}

#[test]
fn absolute_export_slicedata_directory_is_redirected_and_materialized() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("scene/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    let target = temp.path().join("outside/cache");
    let argv = args(&[
        "--slice",
        "1",
        "--export-slicedata",
        target.to_str().unwrap(),
        "input.3mf",
    ]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    let mapped = PathBuf::from(value_after(&plan.args, "--export-slicedata"));
    assert_ne!(mapped, target);
    assert!(mapped.starts_with(&plan.root));
    let entry = mapped.join("1/obj.json");
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    fs::write(&entry, b"cache").unwrap();
    plan.materialize().unwrap();
    assert_eq!(fs::read(target.join("1/obj.json")).unwrap(), b"cache");
}

#[test]
fn pipe_fifo_argument_is_not_rewritten_as_output() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("scene/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    let fifo = temp.path().join("scene/progress.fifo");
    let argv = args(&[
        "--slice",
        "1",
        "--pipe",
        fifo.to_str().unwrap(),
        "input.3mf",
    ]);
    let plan = AttemptPlan::create(
        &argv,
        &source,
        &temp.path().join("artifact/attempts/attempt-1"),
    )
    .unwrap();
    assert_eq!(plan.args[3], argv[3]);
    assert_eq!(
        plan.args.last().unwrap().as_os_str(),
        source.join("input.3mf").as_os_str()
    );
}
