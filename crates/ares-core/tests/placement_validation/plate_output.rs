use std::collections::BTreeSet;

use ares_core::{
    ConfigOverrides, GenerationMetadata, PlaterSession, PlaterSlice, SlicerContext,
    gcode_processor::EMoveType, slice_plater_plate,
};

use super::support::{
    TWO_EXTRUDER, idex_second_below_bed, one_instance_two_extruder,
    one_instance_two_extruder_at_tower,
};

fn extrusion_range(output: &ares_core::ProcessedGCode) -> (f32, f32) {
    let positions = output
        .result
        .moves
        .iter()
        .filter(|vertex| vertex.move_type == EMoveType::Extrude && !vertex.internal_only)
        .map(|vertex| vertex.position[0]);
    positions.fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), x| {
        (min.min(x), max.max(x))
    })
}

#[tokio::test]
async fn window_slice_prints_only_the_copy_on_the_selected_plate() {
    let mut session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    session.add_plate().unwrap();
    let origin = session.plates()[1].origin;
    session
        .translate_instance(0, 1, [origin[0], origin[1], 0.0])
        .unwrap();
    let overrides =
        ConfigOverrides::from_json(br#"{"enable_prime_tower":"0","print_sequence":"by layer"}"#)
            .unwrap();
    let sliced = slice_plater_plate(
        &session,
        PlaterSlice {
            plate: Some(1),
            overrides: &overrides,
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let control_session = PlaterSession::load(one_instance_two_extruder()).unwrap();
    let control = slice_plater_plate(
        &control_session,
        PlaterSlice {
            plate: None,
            overrides: &overrides,
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let (min, max) = extrusion_range(&sliced);
    let (control_min, control_max) = extrusion_range(&control);
    assert!(min.is_finite() && max.is_finite());
    assert!(
        (min - control_min).abs() < 0.01 && (max - control_max).abs() < 0.01,
        "plate 1 printed [{min}, {max}], control [{control_min}, {control_max}]"
    );
}

#[tokio::test]
async fn window_slice_omits_a_below_bed_object_filament() {
    let session = PlaterSession::load(idex_second_below_bed()).unwrap();
    let overrides = ConfigOverrides::default();
    let sliced = slice_plater_plate(
        &session,
        PlaterSlice {
            plate: None,
            overrides: &overrides,
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let extruders: BTreeSet<u8> = sliced
        .result
        .moves
        .iter()
        .filter(|vertex| vertex.move_type == EMoveType::Extrude && !vertex.internal_only)
        .map(|vertex| vertex.extruder_id)
        .collect();
    assert!(
        !extruders.contains(&1),
        "filament 2 was printed: {extruders:?}"
    );
    assert!(extruders.contains(&0), "filament 1 missing: {extruders:?}");
}

#[tokio::test]
async fn prime_tower_outside_uses_the_extruder_area_union() {
    for (area, expected) in [
        ("0x0,190x0,190x200,0x200", true),
        ("0x0,250x0,250x200,0x200", false),
    ] {
        let session = PlaterSession::load(one_instance_two_extruder_at_tower(200, 50)).unwrap();
        let overrides = ConfigOverrides::from_json(
            format!(
                r#"{{"nozzle_diameter":["0.4"],"printable_area":["0x0","324x0","324x200","0x200"],"print_sequence":"by layer","wipe_tower_x":"200","wipe_tower_y":"50","wipe_tower_rotation_angle":"0","extruder_printable_area":["{area}","{area}"],"extruder_printable_height":["200","200"]}}"#
            )
            .as_bytes(),
        )
        .unwrap();
        let sliced = slice_plater_plate(
            &session,
            PlaterSlice {
                plate: None,
                overrides: &overrides,
                validate_print: true,
            },
            GenerationMetadata::default(),
            SlicerContext::new(0),
        )
        .await
        .unwrap_or_else(|error| panic!("area {area}: {error:?}"));
        assert_eq!(sliced.prime_tower_outside, expected, "area {area}");
    }
}
