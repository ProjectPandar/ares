use ares_core::GenerationMetadata;
use serde_json::json;

use super::{DISTINCT, NativeCase, OrcaRunner, with_settings};

const SINGLE_TWO_SLOTS: &[u8] = include_bytes!(
    "../../../../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf"
);

#[test]
fn prints_by_object_belt_models_with_two_used_filaments_on_separate_objects() {
    compare(
        separate_object_filaments_project("by object"),
        "belt-sequential-two-object-filaments-",
    );
}

#[test]
fn prints_by_layer_belt_models_with_two_used_filaments_on_separate_objects() {
    compare(
        separate_object_filaments_project("by layer"),
        "belt-layer-two-object-filaments-",
    );
}

#[test]
fn prints_by_object_belt_models_with_two_used_filaments_on_one_object() {
    compare(
        one_object_two_filaments_project("by object"),
        "belt-sequential-one-object-filaments-",
    );
}

fn compare(input: Vec<u8>, prefix: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt multi-filament printing requires Native OrcaSlicer",
        );
        return;
    };
    NativeCase::slice_live(&runner, &input, prefix).compare(GenerationMetadata::default());
}

fn separate_object_filaments_project(sequence: &str) -> Vec<u8> {
    let input = with_settings(DISTINCT, |config| {
        super::super::super::multi_filament::configure_filaments(config, 2);
        config.insert("print_sequence".into(), json!(sequence));
        config.insert("disable_m73".into(), json!("1"));
        config.insert("belt_slice_rotation_angle".into(), json!("45"));
        config.insert("z_hop".into(), json!(["0"]));
        config.insert("filament_z_hop".into(), json!(["0", "0"]));
    });
    super::super::super::rewrite_project(&input, |member, bytes| {
        if member != "Metadata/model_settings.config" {
            return bytes;
        }
        let config = std::str::from_utf8(&bytes).unwrap();
        let (first, second) = config.split_once("<object id=\"4\">").unwrap();
        let second = second.replacen(
            "key=\"extruder\" value=\"1\"",
            "key=\"extruder\" value=\"2\"",
            1,
        );
        format!("{first}<object id=\"4\">{second}").into_bytes()
    })
}

fn one_object_two_filaments_project(sequence: &str) -> Vec<u8> {
    with_settings(SINGLE_TWO_SLOTS, |config| {
        super::super::super::multi_filament::configure_filaments(config, 2);
        config.insert("print_sequence".into(), json!(sequence));
        config.insert("internal_solid_filament_id".into(), json!("2"));
        config.insert("disable_m73".into(), json!("1"));
    })
}
