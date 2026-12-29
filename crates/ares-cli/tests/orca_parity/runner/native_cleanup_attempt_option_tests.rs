use std::{
    ffi::{OsStr, OsString},
    fs,
    path::Component,
};

use super::super::AttemptPlan;
use super::{value_after, write_file};

fn args(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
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
fn empty_inline_output_value_takes_the_next_word_and_skips_when_missing() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    let input = source.join("input.3mf");
    let argv = args(&["--outputdir=", "out.dir", input.to_str().unwrap()]);
    let plan =
        AttemptPlan::create(&argv, &source, &temp.path().join("artifact/attempt-1")).unwrap();
    assert_eq!(plan.args[0], "--outputdir=");
    assert_eq!(plan.args[1], "out.dir");
    assert_eq!(plan.args[2], input.clone().into_os_string());
    write_file(&plan.cwd.join("out.dir"), "plate_1.gcode", b"gcode");
    plan.materialize().unwrap();
    assert_eq!(
        fs::read(source.join("out.dir/plate_1.gcode")).unwrap(),
        b"gcode"
    );

    for (index, missing) in [
        args(&["--slice", "1", input.to_str().unwrap(), "--outputdir="]),
        args(&["--slice", "1", input.to_str().unwrap(), "--outputdir"]),
    ]
    .into_iter()
    .enumerate()
    {
        let plan = AttemptPlan::create(
            &missing,
            &source,
            &temp.path().join(format!("artifact/attempt-{}", index + 2)),
        )
        .unwrap();
        assert_eq!(plan.args, missing);
    }
}

#[test]
fn pipe_progress_path_is_preserved_and_empty_output_values_map_to_cwd() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("input.3mf"), b"input").unwrap();
    let input = source.join("input.3mf");
    let argv = args(&[
        "--slice",
        "1",
        "--pipe",
        "progress.fifo",
        input.to_str().unwrap(),
    ]);
    let plan =
        AttemptPlan::create(&argv, &source, &temp.path().join("artifact/attempt-1")).unwrap();
    assert_eq!(plan.args[3], "progress.fifo");

    let empty = args(&["--outputdir", "", "--export-stl", input.to_str().unwrap()]);
    let plan =
        AttemptPlan::create(&empty, &source, &temp.path().join("artifact/attempt-2")).unwrap();
    assert_eq!(plan.args[1], "");
    write_file(&plan.cwd, "mesh.stl", b"stl");
    plan.materialize().unwrap();
    assert_eq!(fs::read(source.join("mesh.stl")).unwrap(), b"stl");
}
