use ares_core::{
    ConfigOverrides, GenerationMetadata, PlaterSession, PlaterSlice, PlaterValidation,
    PrintValidationKind, SliceError, SlicerContext, slice_plater_plate, validate_plater_plate,
};

#[path = "placement_validation/plate_output.rs"]
mod plate_output;
#[path = "placement_validation/support.rs"]
mod support;
use support::{
    H2D, IDEX_COPY, TWO_EXTRUDER, one_instance_two_extruder, placement_of, sinking_cantilever,
    two_extruder_areas, two_plates_straddling, two_same_name_objects, validate,
};

async fn validate_plater_outcome(
    session: &PlaterSession,
    overrides: &ConfigOverrides,
) -> ares_core::PlateValidationOutcome {
    validate(session, overrides).await.unwrap()
}

#[tokio::test]
async fn partly_outside_non_printable_is_suppressed_and_reported_as_object_clashed() {
    let mut session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let keys = session.plates()[0].instances.clone();
    let (object, instance) = keys[1];
    session
        .translate_instance(object, instance, [150.0, 0.0, 0.0])
        .unwrap();
    let overrides =
        ConfigOverrides::from_json(br#"{"enable_prime_tower":"0","print_sequence":"by layer"}"#)
            .unwrap();
    let outcome = validate_plater_outcome(&session, &overrides).await;
    assert_eq!(
        outcome.placement.object_clashed.as_deref(),
        Some(
            "Following objects are laid over the boundary of plate or exceeds the height limit:\noverhang.stl\nPlease solve the problem by moving it totally on or off the plate, and confirming that the height is within the build volume.\n"
        )
    );
    assert!(outcome.warnings.is_empty());
}

#[tokio::test]
async fn placement_uses_the_resolved_printable_area() {
    let mut session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let keys = session.plates()[0].instances.clone();
    let (object, instance) = keys[1];
    session
        .translate_instance(object, instance, [150.0, 0.0, 0.0])
        .unwrap();
    let overrides = ConfigOverrides::from_json(
        br#"{"printable_area":["0x0","400x0","400x200","0x200"],"enable_prime_tower":"0","print_sequence":"by layer"}"#,
    )
    .unwrap();
    let placement = placement_of(validate(&session, &overrides).await);
    assert_eq!(placement.object_clashed, None);
}

#[tokio::test]
async fn duplicate_object_names_are_both_listed() {
    let session = PlaterSession::load(two_same_name_objects()).unwrap();
    let placement = placement_of(validate(&session, &ConfigOverrides::default()).await);
    let text = placement.object_clashed.expect("both objects clash");
    assert_eq!(text.matches("cantilever-with-gap").count(), 2, "{text}");
}

#[tokio::test]
async fn scene_objects_from_another_plate_are_checked() {
    let session = PlaterSession::load(two_plates_straddling()).unwrap();
    let first = validate_plater_plate(
        &session,
        PlaterValidation {
            plate: Some(1),
            overrides: &ConfigOverrides::default(),
        },
        SlicerContext::new(0),
    )
    .await;
    assert!(
        placement_of(first)
            .object_clashed
            .as_deref()
            .is_some_and(|text| text.contains("straddler")),
        "plate 1 must see the object owned by plate 2"
    );
    let second = validate_plater_plate(
        &session,
        PlaterValidation {
            plate: Some(2),
            overrides: &ConfigOverrides::default(),
        },
        SlicerContext::new(0),
    )
    .await;
    assert!(
        placement_of(second)
            .object_clashed
            .is_some_and(|text| text.contains("straddler"))
    );
}

#[tokio::test]
async fn collision_volume_is_reported_as_object_clashed_on_one_extruder() {
    let session = PlaterSession::load(support::CANTILEVER.to_vec()).unwrap();
    let overrides = ConfigOverrides::from_json(
        br#"{"bed_exclude_volumes":"0..100;100x105,120x105,120x115,100x115"}"#,
    )
    .unwrap();
    let placement = placement_of(validate(&session, &overrides).await);
    assert!(
        placement
            .object_clashed
            .as_deref()
            .is_some_and(|text| text.contains("cantilever-with-gap")),
        "{placement:?}"
    );
}

#[tokio::test]
async fn sinking_volume_uses_the_box_above_the_bed() {
    let session = PlaterSession::load(sinking_cantilever()).unwrap();
    let placement = placement_of(validate(&session, &ConfigOverrides::default()).await);
    assert_eq!(placement.object_clashed, None, "{placement:?}");
}

#[tokio::test]
async fn extruder_area_with_unsupported_shape_counts_as_inside() {
    let mut session = PlaterSession::load(H2D.to_vec()).unwrap();
    session
        .set_plate_filament_grouping(0, "Manual", Some(vec![2]))
        .unwrap();
    let overrides = ConfigOverrides::from_json(
        br#"{"printable_area":["175x0","262x87","350x175","262x262","175x350","87x262","0x175","87x87"],"extruder_printable_area":["0x0,350x0,350x320,0x320","0x0,60x0,60x10,10x10,10x200,0x200"],"extruder_printable_height":["320","325"]}"#,
    )
    .unwrap();
    let placement = placement_of(validate(&session, &overrides).await);
    assert_eq!(placement.right_extruder_unprintable, None);
}

#[tokio::test]
async fn extruder_area_has_upper_limit_with_zero_bed_height_on_rectangular_bed() {
    let mut session = PlaterSession::load(H2D.to_vec()).unwrap();
    session
        .set_plate_filament_grouping(0, "Manual", Some(vec![2]))
        .unwrap();
    let overrides = ConfigOverrides::from_json(
        br#"{"printable_height":"0","extruder_printable_area":["0x0,350x0,350x320,0x320","0x0,500x0,500x500,0x500"],"extruder_printable_height":["0","0"]}"#,
    )
    .unwrap();
    let placement = placement_of(validate(&session, &overrides).await);
    assert_eq!(
        placement.right_extruder_unprintable.as_deref(),
        Some(
            "The position or size of the model compound.stl exceeds the right nozzle's printable range. Please check and adjust the part's position or size to fit the printable range:\nRight nozzle: X:0-500, Y:0-500, Z:0-0"
        )
    );
}

#[tokio::test]
async fn extruder_unprintable_uses_native_text_and_regroup_for_bbl() {
    let mut session = PlaterSession::load(H2D.to_vec()).unwrap();
    session
        .set_plate_filament_grouping(0, "Manual", Some(vec![2]))
        .unwrap();
    let overrides = two_extruder_areas("0x0,60x0,60x200,0x200");
    let outcome = validate_plater_outcome(&session, &overrides).await;
    assert_eq!(outcome.placement.left_extruder_unprintable, None);
    assert_eq!(
        outcome.placement.right_extruder_unprintable.as_deref(),
        Some(
            "The position or size of the model compound.stl exceeds the right nozzle's printable range. Please check and adjust the part's position or size to fit the printable range:\nRight nozzle: X:0-60, Y:0-200, Z:0-325"
        )
    );
    assert!(outcome.placement.regroup);

    let mut left = PlaterSession::load(H2D.to_vec()).unwrap();
    left.set_plate_filament_grouping(0, "Manual", Some(vec![1]))
        .unwrap();
    let overrides = ConfigOverrides::from_json(
        br#"{"extruder_printable_area":["0x0,60x0,60x200,0x200","0x0,350x0,350x320,0x320"],"extruder_printable_height":["320","325"]}"#,
    )
    .unwrap();
    let outcome = validate_plater_outcome(&left, &overrides).await;
    assert_eq!(outcome.placement.right_extruder_unprintable, None);
    assert_eq!(
        outcome.placement.left_extruder_unprintable.as_deref(),
        Some(
            "The position or size of the model compound.stl exceeds the left nozzle's printable range. Please check and adjust the part's position or size to fit the printable range:\nLeft nozzle: X:0-60, Y:0-200, Z:0-320\n"
        )
    );
    assert!(outcome.placement.regroup);
}

#[tokio::test]
async fn idex_reserved_zone_blocks_validation_and_slice() {
    let mut session = PlaterSession::load(IDEX_COPY.to_vec()).unwrap();
    session.translate_instance(0, 0, [150.0, 0.0, 0.0]).unwrap();
    let overrides = ConfigOverrides::default();
    let message = "Cannot slice: an object overlaps an area reserved for IDEX/IQEX parallel printing (a secondary zone, or a carriage clearance strip inside the primary zone).";
    let validation = validate_plater_plate(
        &session,
        PlaterValidation {
            plate: None,
            overrides: &overrides,
        },
        SlicerContext::new(0),
    )
    .await
    .unwrap_err();
    let SliceError::Validate {
        kind,
        message: actual,
        validation: data,
        ..
    } = &validation
    else {
        panic!("expected validation error: {validation:?}");
    };
    assert_eq!(*kind, PrintValidationKind::Generic);
    assert_eq!(actual, message);
    assert_eq!(
        data.placement
            .as_ref()
            .and_then(|p| p.imex_error.as_deref()),
        Some(message)
    );

    let slice = slice_plater_plate(
        &mut session,
        PlaterSlice {
            plate: None,
            overrides: &overrides,
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap_err();
    assert!(matches!(slice, SliceError::Validate { ref message, .. } if message == message));
}

#[tokio::test]
async fn idex_tower_is_not_printed_for_a_one_colour_plate() {
    let session = PlaterSession::load(IDEX_COPY.to_vec()).unwrap();
    let overrides = ConfigOverrides::from_json(
        br#"{"enable_prime_tower":"1","wipe_tower_x":"300","wipe_tower_y":"100","wipe_tower_rotation_angle":"0"}"#,
    )
    .unwrap();
    let placement = placement_of(validate(&session, &overrides).await);
    assert_eq!(placement.imex_error, None, "{placement:?}");
}

#[tokio::test]
async fn prime_tower_outside_comes_from_the_finished_slice() {
    let mut session = PlaterSession::load(one_instance_two_extruder()).unwrap();
    let overrides = ConfigOverrides::from_json(
        br#"{"print_sequence":"by layer","wipe_tower_x":"200","wipe_tower_y":"50","wipe_tower_rotation_angle":"0","extruder_printable_area":["0x0,10x0"],"extruder_printable_height":["200"]}"#,
    )
    .unwrap();
    let live = validate_plater_outcome(&session, &overrides).await;
    assert!(live.placement.is_empty(), "{:?}", live.placement);
    let sliced = slice_plater_plate(
        &mut session,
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
    assert!(sliced.prime_tower_outside);
}

#[tokio::test]
async fn plate_print_sequence_suppresses_the_tower_for_two_instances() {
    let session = PlaterSession::load(support::idex_by_object_two_colours()).unwrap();
    let overrides = ConfigOverrides::from_json(
        br#"{"enable_prime_tower":"1","wipe_tower_x":"300","wipe_tower_y":"100","wipe_tower_rotation_angle":"0"}"#,
    )
    .unwrap();
    let placement = placement_of(validate(&session, &overrides).await);
    assert_eq!(placement.imex_error, None, "{placement:?}");
}
