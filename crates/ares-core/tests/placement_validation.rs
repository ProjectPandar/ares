use ares_core::{
    ConfigOverrides, GenerationMetadata, PlaterSession, PlaterSlice, PlaterValidation,
    PrintValidationKind, SliceError, SlicerContext, slice_plater_plate, validate_plater_plate,
};

const TWO_EXTRUDER: &[u8] =
    include_bytes!("../../../tests/parity/prime-tower-warning/two-extruder.3mf");
const H2D: &[u8] =
    include_bytes!("../../../tests/parity/brim-extruder-printable/single-pla-right.3mf");
const IDEX_COPY: &[u8] =
    include_bytes!("../../../tests/parity/imex-plate-routing/whole-file/idex-copy-standard.3mf");

fn two_extruder_areas(area: &str) -> ConfigOverrides {
    ConfigOverrides::from_json(
        format!(
            r#"{{"extruder_printable_area":["0x0,350x0,350x320,0x320","{}"],"extruder_printable_height":["320","325"]}}"#,
            area
        )
        .as_bytes(),
    )
    .unwrap()
}

async fn validate(
    session: &PlaterSession,
    overrides: &ConfigOverrides,
) -> Result<ares_core::PlateValidationOutcome, SliceError> {
    validate_plater_plate(
        session,
        PlaterValidation {
            plate: None,
            overrides,
        },
        SlicerContext::new(0),
    )
    .await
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

async fn validate_plater_outcome(
    session: &PlaterSession,
    overrides: &ConfigOverrides,
) -> ares_core::PlateValidationOutcome {
    validate(session, overrides).await.unwrap()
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
    .unwrap_err();
    assert!(matches!(slice, SliceError::Validate { ref message, .. } if message == message));
}

#[tokio::test]
async fn prime_tower_outside_is_reported_with_the_validation_error() {
    let session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let overrides = ConfigOverrides::from_json(br#"{"print_sequence":"by layer"}"#).unwrap();
    let error = validate(&session, &overrides).await.unwrap_err();
    assert!(error.is_validation_error());
    let placement = error
        .validation_placement()
        .expect("placement attached to error");
    assert!(placement.prime_tower_outside);
    assert_eq!(placement.object_clashed, None);
}
