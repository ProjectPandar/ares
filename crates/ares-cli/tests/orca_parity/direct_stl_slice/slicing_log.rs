use super::{
    OrcaRunner,
    stock::{P1S, X1_CARBON, compare_log, compare_refusal, slice_args},
};

const LOG: &[u8] = b"found slicing or export error for partplate 1\n";

fn compare(profiles: [&str; 3], model: &str, options: &[&str], log: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let argv = slice_args(profiles, &[model], options);
    compare_refusal(&runner, &argv, -100);
    let record = compare_log(&runner, log);
    if log.is_some() {
        assert_eq!(record, LOG);
    } else {
        assert!(record.is_empty());
    }
}

#[test]
fn raw_empty_print_logs_slicing_failure() {
    compare(
        X1_CARBON,
        "export-stl-arranged-convert-unit/meter.stl",
        &[],
        Some("00000.log"),
    );
}

#[test]
fn raw_no_layers_logs_slicing_failure() {
    compare(
        P1S,
        "inspect-paint-tiny/tiny-cube.stl",
        &[],
        Some("00000.log"),
    );
}

#[test]
fn raw_tiny_empty_print_logs_slicing_failure() {
    compare(
        X1_CARBON,
        "stl-export-orient/tiny.stl",
        &[],
        Some("00000.log"),
    );
}

#[test]
fn raw_debug_zero_suppresses_slicing_record() {
    compare(
        X1_CARBON,
        "export-stl-arranged-convert-unit/meter.stl",
        &["--debug", "0"],
        None,
    );
}

#[test]
fn raw_logfile_redirects_slicing_record() {
    compare(
        X1_CARBON,
        "export-stl-arranged-convert-unit/meter.stl",
        &["--logfile", "check.log"],
        Some("check.log"),
    );
}
