use ares_core::GenerationMetadata;
use serde_json::json;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const DISTINCT: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/by-object.3mf");

#[test]
fn by_object_marked_belt_purge_object_with_brim_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt By-object marked purge admission requires Native OrcaSlicer",
        );
        return;
    };
    for enabled in ["0", "1"] {
        let input = marked_project(false, enabled);
        NativeCase::slice_live(
            &runner,
            &input,
            &format!("belt-by-object-marked-purge-brim-{enabled}-"),
        )
        .compare(GenerationMetadata::default());
    }
}

#[test]
fn by_object_marked_belt_purge_object_two_slots_skips_alignment() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt By-object marked purge admission requires Native OrcaSlicer",
        );
        return;
    };
    for enabled in ["0", "1"] {
        let input = marked_project(true, enabled);
        NativeCase::slice_live(
            &runner,
            &input,
            &format!("belt-by-object-marked-purge-two-slots-{enabled}-"),
        )
        .compare(GenerationMetadata::default());
    }
}

fn marked_project(two_slots: bool, enabled: &str) -> Vec<u8> {
    super::rewrite_project(DISTINCT, |member, bytes| match member {
        "Metadata/project_settings.config" => {
            let mut config: serde_json::Map<String, serde_json::Value> =
                serde_json::from_slice(&bytes).unwrap();
            config.insert("enable_belt_purge_tower".into(), json!(enabled));
            if two_slots {
                super::multi_filament::configure_filaments(&mut config, 2);
                config.insert("disable_m73".into(), json!("1"));
                config.insert("belt_slice_rotation_angle".into(), json!("45"));
                config.insert("z_hop".into(), json!(["0"]));
                config.insert("filament_z_hop".into(), json!(["0", "0"]));
            } else {
                config.insert("brim_type".into(), json!("outer_only"));
                config.insert("brim_width".into(), json!("5"));
                config.insert("brim_object_gap".into(), json!("0"));
            }
            serde_json::to_vec(&config).unwrap()
        }
        "Metadata/model_settings.config" => {
            let config = std::str::from_utf8(&bytes).unwrap();
            let object = "<object id=\"2\">";
            assert_eq!(config.matches(object).count(), 1);
            let marked = config.replace(
                object,
                &format!("{object}\n    <metadata key=\"belt_purge_tower_object\" value=\"1\"/>"),
            );
            if two_slots {
                let (first, second) = marked.split_once("<object id=\"4\">").unwrap();
                let second = second.replacen(
                    "key=\"extruder\" value=\"1\"",
                    "key=\"extruder\" value=\"2\"",
                    1,
                );
                format!("{first}<object id=\"4\">{second}").into_bytes()
            } else {
                marked.into_bytes()
            }
        }
        _ => bytes,
    })
}
