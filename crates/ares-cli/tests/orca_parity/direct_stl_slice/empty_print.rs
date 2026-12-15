use super::{OrcaRunner, stock::*};

const METER: &str = "export-stl-arranged-convert-unit/meter.stl";
const TINY: &str = "stl-export-orient/tiny.stl";
const EMPTY: &str = "The print is empty. The model is not printable with current print settings.\n";
const FIRST_LAYER: &str = "tiny.stl: One object has an empty first layer and can't be printed. Please Cut the bottom or enable supports.\n";

fn compare(profiles: [&str; 3], models: &[&str], options: &[&str], expected: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let args = slice_args(profiles, models, options);
    let native = compare_refusal(&runner, &args, -100);
    assert_eq!(
        native.stderr,
        expected.as_bytes(),
        "{:?}",
        runner.work_dir()
    );
}

macro_rules! empty_prints {
    ($printer:ident, $profiles:ident) => {
        mod $printer {
            use super::*;

            #[test]
            fn meter_mesh() {
                compare($profiles, &[METER], &[], EMPTY);
            }

            #[test]
            fn tiny_mesh() {
                compare($profiles, &[TINY], &[], EMPTY);
            }
        }
    };
}

empty_prints!(x1_carbon, X1_CARBON);
empty_prints!(a1, A1);
empty_prints!(mk4, MK4);
empty_prints!(k1, K1);
empty_prints!(voron_24, VORON_24);
empty_prints!(qidi_q1_pro, QIDI_Q1_PRO);
empty_prints!(neptune_4, NEPTUNE_4);

#[test]
fn both_objects_have_no_printing_tool() {
    compare(MK4, &[TINY, TINY], &[], EMPTY);
}

#[test]
fn printable_sibling_keeps_the_named_first_layer_error() {
    compare(MK4, &[TINY, "cube10.stl"], &[], FIRST_LAYER);
}

#[test]
fn sequential_print_collects_object_layers() {
    compare(
        A1,
        &[TINY],
        &["--arrange", "0", "--print-sequence", "by object"],
        FIRST_LAYER,
    );
}

#[test]
fn smooth_timelapse_requests_a_tower() {
    compare(
        A1,
        &[TINY],
        &[
            "--arrange",
            "0",
            "--timelapse-type",
            "1",
            "--enable-prime-tower",
        ],
        FIRST_LAYER,
    );
}

#[test]
fn traditional_timelapse_checks_the_last_tool() {
    compare(
        A1,
        &[TINY],
        &[
            "--arrange",
            "0",
            "--timelapse-type",
            "0",
            "--enable-prime-tower",
        ],
        EMPTY,
    );
}

#[test]
fn missing_layers_are_rejected_before_tool_ordering() {
    compare(
        A1,
        &["inspect-paint-tiny/tiny-cube.stl"],
        &[],
        "No layers were detected. You might want to repair the model or check its size or thickness and retry.\n\n",
    );
}
