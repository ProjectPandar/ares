use ares_core::GenerationMetadata;
use serde_json::Value;

use super::{
    OrcaRunner, native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive,
};

const CONTACT: &[u8] = include_bytes!(
    "../../../../../tests/parity/per-object-skirt-combine/multi-instance-contact.3mf"
);
const FAR: &[u8] =
    include_bytes!("../../../../../tests/parity/per-object-skirt-combine/multi-instance-far.3mf");

fn compare(project: &[u8], label: &str, edits: &[(&str, &str)], expected: (usize, usize)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = rewrite_archive(project, |name, text| {
        (name == "Metadata/project_settings.config").then(|| {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            for &(key, value) in edits {
                assert!(settings.get(key).is_some());
                settings[key] = Value::from(value);
            }
            settings.to_string()
        })
    });
    let native = NativeCase::slice_live(&runner, &project, label);
    let (_, first_layer) = native.native.split_once(";Z:0.2\n").unwrap();
    let (first_layer, _) = first_layer.split_once(";LAYER_CHANGE\n").unwrap();
    assert_eq!(
        (blocks(first_layer, "Brim"), blocks(first_layer, "Skirt")),
        expected
    );
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

fn blocks(layer: &str, role: &str) -> usize {
    layer
        .split(";TYPE:")
        .skip(1)
        .filter(|block| block.lines().next() == Some(role))
        .inspect(|block| {
            assert!(block.lines().any(|line| {
                let mut words = line.split(';').next().unwrap().split_whitespace();
                matches!(words.next(), Some("G1" | "G2" | "G3"))
                    && words.clone().any(|word| word.starts_with(['X', 'Y']))
                    && words.any(|word| {
                        word.strip_prefix('E')
                            .and_then(|value| value.parse::<f64>().ok())
                            .is_some_and(|extrusion| extrusion > 0.0)
                    })
            }));
        })
        .count()
}

fn zero_height(skirt_type: &str, loops: &str, label: &str) {
    compare(
        CONTACT,
        label,
        &[
            ("skirt_type", skirt_type),
            ("skirt_height", "0"),
            ("skirt_loops", loops),
        ],
        (1, 0),
    );
}

#[test]
fn contacting_brims_combine_without_a_combined_skirt() {
    zero_height("combined", "0", "zero-height-brim-combined-no-loops-");
}

#[test]
fn contacting_brims_combine_without_a_per_object_skirt() {
    zero_height("perobject", "0", "zero-height-brim-per-object-no-loops-");
}

#[test]
fn zero_height_combined_skirt_skips_loops_but_combines_brims() {
    zero_height("combined", "2", "zero-height-brim-combined-loops-");
}

#[test]
fn zero_height_per_object_skirt_skips_loops_but_combines_brims() {
    zero_height("perobject", "2", "zero-height-brim-per-object-loops-");
}

#[test]
fn contacting_brims_combine_with_a_printed_skirt() {
    compare(CONTACT, "grouped-brim-printed-skirt-", &[], (1, 1));
}

#[test]
fn contacting_brims_combine_with_positive_height_and_zero_loops() {
    compare(
        CONTACT,
        "grouped-brim-positive-height-no-loops-",
        &[("skirt_loops", "0")],
        (1, 0),
    );
}

#[test]
fn distant_brims_stay_separate_without_a_skirt() {
    compare(
        FAR,
        "zero-height-brim-distant-",
        &[("skirt_height", "0"), ("skirt_loops", "0")],
        (3, 0),
    );
}

#[test]
fn contacting_brims_stay_separate_when_combining_is_disabled() {
    compare(
        CONTACT,
        "zero-height-brim-uncombined-",
        &[
            ("skirt_height", "0"),
            ("skirt_loops", "0"),
            ("combine_brims", "0"),
        ],
        (3, 0),
    );
}

#[test]
fn disabling_both_skirt_and_brim_emits_neither() {
    compare(
        CONTACT,
        "zero-height-brim-none-",
        &[
            ("skirt_height", "0"),
            ("skirt_loops", "0"),
            ("brim_type", "no_brim"),
            ("brim_width", "0"),
        ],
        (0, 0),
    );
}
