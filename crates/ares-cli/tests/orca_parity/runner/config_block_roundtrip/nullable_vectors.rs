#[path = "nullable_vectors/auto_brim_volume_groups.rs"]
mod auto_brim_volume_groups;
#[path = "nullable_vectors/bridge_fan_requests.rs"]
mod bridge_fan_requests;
#[path = "nullable_vectors/defaults_nil.rs"]
mod defaults_nil;
#[path = "nullable_vectors/filament_group_by_object_check.rs"]
mod filament_group_by_object_check;
#[path = "nullable_vectors/filament_group_cli_matrix.rs"]
mod filament_group_cli_matrix;
#[path = "nullable_vectors/filament_group_dynamic_export.rs"]
mod filament_group_dynamic_export;
#[path = "nullable_vectors/filament_group_dynamic_fallback.rs"]
mod filament_group_dynamic_fallback;
#[path = "nullable_vectors/filament_group_empty_ams.rs"]
mod filament_group_empty_ams;
#[path = "nullable_vectors/filament_group_flush.rs"]
mod filament_group_flush;
#[path = "nullable_vectors/filament_group_flush_context.rs"]
mod filament_group_flush_context;
#[path = "nullable_vectors/filament_group_flush_geometry.rs"]
mod filament_group_flush_geometry;
#[path = "nullable_vectors/filament_group_flush_mechanisms.rs"]
mod filament_group_flush_mechanisms;
#[path = "nullable_vectors/filament_group_flush_nozzle_stats.rs"]
mod filament_group_flush_nozzle_stats;
#[path = "nullable_vectors/filament_group_flush_remembered_pair.rs"]
mod filament_group_flush_remembered_pair;
#[path = "nullable_vectors/filament_group_flush_restriction_pairs.rs"]
mod filament_group_flush_restriction_pairs;
#[path = "nullable_vectors/filament_group_flush_unused.rs"]
mod filament_group_flush_unused;
#[path = "nullable_vectors/filament_group_h2c_auto_flush.rs"]
mod filament_group_h2c_auto_flush;
#[path = "nullable_vectors/filament_group_manual_empty_heads.rs"]
mod filament_group_manual_empty_heads;
#[path = "nullable_vectors/filament_group_manual_plate_map.rs"]
mod filament_group_manual_plate_map;
#[path = "nullable_vectors/filament_group_nozzle_carry.rs"]
mod filament_group_nozzle_carry;
#[path = "nullable_vectors/filament_group_scoped_sequence.rs"]
mod filament_group_scoped_sequence;
#[path = "nullable_vectors/filament_group_sequential.rs"]
mod filament_group_sequential;
#[path = "nullable_vectors/filament_variant_members.rs"]
mod filament_variant_members;
#[path = "nullable_vectors/h2c_sequential_incoming_tool.rs"]
mod h2c_sequential_incoming_tool;
#[path = "nullable_vectors/inner_wall_speed.rs"]
mod inner_wall_speed;

#[path = "nullable_vectors/inner_wall_speed_readers.rs"]
mod inner_wall_speed_readers;
#[path = "nullable_vectors/input.rs"]
mod input;
#[path = "nullable_vectors/machine_envelope.rs"]
mod machine_envelope;
#[path = "nullable_vectors/mapped_nozzle.rs"]
mod mapped_nozzle;
#[path = "nullable_vectors/mixed_nozzle_diameter.rs"]
mod mixed_nozzle_diameter;
#[path = "nullable_vectors/multihead_snapshot.rs"]
mod multihead_snapshot;
#[path = "nullable_vectors/non_bbl_auto_map.rs"]
mod non_bbl_auto_map;
#[path = "nullable_vectors/nozzle_diameters.rs"]
mod nozzle_diameters;
#[path = "nullable_vectors/nozzle_ids.rs"]
mod nozzle_ids;
#[path = "nullable_vectors/nozzle_manual.rs"]
mod nozzle_manual;
#[path = "nullable_vectors/overlays.rs"]
mod overlays;
#[path = "nullable_vectors/plate_metadata_order.rs"]
mod plate_metadata_order;
#[path = "nullable_vectors/printed_skirt.rs"]
mod printed_skirt;
#[path = "nullable_vectors/process_vector_readers.rs"]
mod process_vector_readers;
#[path = "nullable_vectors/retraction_column.rs"]
mod retraction_column;
#[path = "nullable_vectors/scalar_authored.rs"]
mod scalar_authored;
#[path = "nullable_vectors/scalar_wire.rs"]
mod scalar_wire;
#[path = "nullable_vectors/startup_filament_ids.rs"]
mod startup_filament_ids;
#[path = "nullable_vectors/timelapse_toolchange.rs"]
mod timelapse_toolchange;

use serde_json::{Map, Value, json};

#[test]
fn native_three_nullable_region_vectors_round_trip_public_options() {
    let Some((runner, native)) = super::definition_defaults::native_defaults() else {
        return;
    };
    let fields = [
        ("enable_overhang_speed", "bools_nullable"),
        ("slowdown_for_curled_perimeters", "bools_nullable"),
        ("outer_wall_speed", "floats_nullable"),
    ];
    let requested: Map<String, Value> = fields
        .iter()
        .map(|(key, _)| {
            assert!(native[key].is_array(), "Native vector qualification: {key}");
            ((*key).to_owned(), native[key].clone())
        })
        .collect();
    let requested = Value::Object(requested);
    let typed = serde_json::from_value::<ares_core::ProcessRegionSourceOptions>(requested.clone())
        .map_err(|error| error.to_string())
        .map(|options| serde_json::to_value(options).unwrap());
    let options = serde_json::from_value::<ares_core::SliceOptions>(requested.clone())
        .map_err(|error| error.to_string())
        .map(|options| options.values().clone());
    let schema: Value = serde_json::from_slice(ares_core::print_config_def_json()).unwrap();
    let mut failures = Vec::new();
    let mut observations = Vec::new();
    for (key, kind) in fields {
        let definition = schema["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|definition| definition["key"] == key)
            .unwrap();
        let token = native[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|element| element.as_str().unwrap())
            .collect::<Vec<_>>()
            .join(",");
        let decoded = ares_core::decode_config_value_by_key(key, &token);
        let encoded = decoded
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|decoded| ares_core::encode_config_value_by_key(key, decoded));
        let decoded_value = decoded
            .as_ref()
            .ok()
            .map(|decoded| serde_json::from_str::<Value>(decoded).unwrap());
        let typed_matches = typed
            .as_ref()
            .is_ok_and(|exported| exported[key] == native[key]);
        let requested_matches = options
            .as_ref()
            .is_ok_and(|exported| exported[key] == native[key]);
        // The codec returns typed JSON, while Native settings stores wire strings.
        // Retain exact array shape/value/nil order and byte-exact wire re-encoding.
        let expected_decoded = Value::Array(
            native[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|element| {
                    let value = element.as_str().unwrap();
                    if value == "nil" {
                        Value::Null
                    } else if kind == "bools_nullable" {
                        match value {
                            "0" => Value::Bool(false),
                            "1" => Value::Bool(true),
                            _ => panic!("unqualified Native bool value {value:?}"),
                        }
                    } else {
                        json!(value.parse::<f64>().unwrap())
                    }
                })
                .collect(),
        );
        let codec_matches = decoded_value.as_ref() == Some(&expected_decoded)
            && encoded.as_deref() == Ok(token.as_str());
        let schema_matches = definition["type"] == kind && definition["nullable"] == true;
        if !(typed_matches && requested_matches && codec_matches && schema_matches) {
            failures.push(key);
        }
        observations.push(json!({
            "key": key, "native": native[key], "native_token": token,
            "public_definition": definition, "decoded": decoded, "expected_typed_json": expected_decoded, "encoded": encoded,
            "typed_matches": typed_matches, "requested_matches": requested_matches,
            "codec_matches": codec_matches, "schema_matches": schema_matches,
        }));
    }
    let artifact = runner.work.join("three-nullable-vectors.json");
    std::fs::write(
        &artifact,
        serde_json::to_vec_pretty(&json!({
            "native_values": requested, "typed_export": typed,
            "requested_export": options, "observations": observations,
            "failed_keys": failures,
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(
        failures.is_empty(),
        "public nullable vector contracts differ for {failures:?}; see {artifact:?}"
    );
}
