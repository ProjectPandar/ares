use super::{OrcaRunner, stock::*};

const BRANCH: &str = "arachne/short-branch.stl";

fn exclusion(model: &str, args: &[&str], log: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let argv = slice_args(KOBRA_3, &[model], args);
    let native = compare_refusal(&runner, &argv, -64);
    assert!(
        native
            .stderr
            .ends_with(b"There may be collisions when printing.\n\n")
    );
    let record = compare_log(&runner, log);
    if log.is_some() {
        assert_eq!(
            record,
            [b"got error when validate: ".as_slice(), &native.stderr].concat()
        );
    }
}

#[test]
fn default_log_keeps_the_exclusion_message_newline() {
    exclusion(BRANCH, &[], Some("00000.log"));
}

#[test]
fn exclusion_precedes_tool_ordering_on_a_tiny_mesh() {
    exclusion("stl-export-orient/tiny.stl", &[], Some("00000.log"));
}

#[test]
fn fatal_only_logging_does_not_create_a_file() {
    exclusion(BRANCH, &["--debug", "0"], None);
}

#[test]
fn error_level_includes_the_validation_record() {
    exclusion(BRANCH, &["--debug", "1"], Some("00000.log"));
}

#[test]
fn explicit_logfile_receives_the_only_record() {
    exclusion(BRANCH, &["--logfile", "check.log"], Some("check.log"));
}

#[test]
fn default_settings_report_extrusion_validation_with_one_newline() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let model =
        crate::runner::repo_root().join("tests/parity/export-stl-arranged-convert-unit/meter.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        model.into_os_string(),
    ];
    let native = compare_refusal(&runner, &argv, -51);
    assert!(native.stderr.starts_with(b"Relative extruder addressing"));
    assert!(native.stderr.ends_with(b"layer_gcode.\n"));
    let record = compare_log(&runner, Some("00000.log"));
    assert_eq!(
        record,
        [b"got error when validate: ".as_slice(), &native.stderr].concat()
    );
}
