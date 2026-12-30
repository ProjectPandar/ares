use ares_core::{
    BedFilamentMismatch, ConfigOverrides, GenerationMetadata, PlaterSession, PlaterSlice,
    PlaterValidation, PrintValidationKind, SliceError, SlicerContext, slice_plater_plate,
    validate_plater_plate,
};

const BELT: &[u8] =
    include_bytes!("../../../tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf");
const CANTILEVER: &[u8] =
    include_bytes!("../../../tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf");
const MULTI_BED: &[u8] =
    include_bytes!("../../../tests/parity/validation/print-bed-multi-used.3mf");

#[tokio::test]
async fn live_validation_returns_the_slice_validation_warning() {
    let mut session = PlaterSession::load(BELT.to_vec()).unwrap();
    let overrides = ConfigOverrides::default();
    let live = validate_plater_plate(
        &session,
        PlaterValidation {
            plate: None,
            overrides: &overrides,
        },
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    assert!(!live.warnings.is_empty());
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
    assert_eq!(live.warnings, sliced.validation_warnings);
}

#[tokio::test]
async fn live_validation_returns_the_slice_validation_error_and_link() {
    let mut session = PlaterSession::load(CANTILEVER.to_vec()).unwrap();
    let overrides = ConfigOverrides::from_json(br#"{"layer_height":"0.9"}"#).unwrap();
    let live = validate_plater_plate(
        &session,
        PlaterValidation {
            plate: None,
            overrides: &overrides,
        },
        SlicerContext::new(0),
    )
    .await
    .unwrap_err();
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
    .unwrap_err();
    let (
        SliceError::Validate {
            message,
            validation,
            ..
        },
        SliceError::Validate {
            message: sliced_message,
            validation: sliced_validation,
            ..
        },
    ) = (&live, &sliced)
    else {
        panic!("expected validation errors: {live:?} / {sliced:?}");
    };
    assert_eq!(message, sliced_message);
    assert_eq!(validation.link, sliced_validation.link);
    assert!(validation.link.is_some());
}

#[tokio::test]
async fn empty_plate_has_no_live_validation_result() {
    let mut session = PlaterSession::load(CANTILEVER.to_vec()).unwrap();
    session.delete_all_objects().unwrap();
    let overrides = ConfigOverrides::default();
    let live = validate_plater_plate(
        &session,
        PlaterValidation {
            plate: None,
            overrides: &overrides,
        },
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    assert!(live.warnings.is_empty());
    assert!(live.placement.is_empty());
}

#[tokio::test]
async fn bed_mismatch_carries_raw_cli_text_and_window_parameters() {
    let session = PlaterSession::load(MULTI_BED.to_vec()).unwrap();
    let overrides = ConfigOverrides::from_json(br#"{"hot_plate_temp":["55","0"]}"#).unwrap();
    let error = validate_plater_plate(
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
        message,
        validation,
        ..
    } = &error
    else {
        panic!("expected validation error: {error:?}");
    };
    assert_eq!(*kind, PrintValidationKind::FilamentNotMatchBedType);
    // CLI/raw core text stays unchanged.
    assert_eq!(
        message,
        "Plate 1: High Temp Plate does not support filament 2\n"
    );
    assert_eq!(
        validation.bed_filament(),
        Some(&BedFilamentMismatch {
            plate: 1,
            bed: "High Temp Plate".to_owned(),
            filament: 2,
            warning: false,
        })
    );

    let warning_session = PlaterSession::load(CANTILEVER.to_vec()).unwrap();
    let warning_overrides =
        ConfigOverrides::from_json(br#"{"cool_plate_temp":["0"],"support_multi_bed_types":"1"}"#)
            .unwrap();
    let warnings = validate_plater_plate(
        &warning_session,
        PlaterValidation {
            plate: None,
            overrides: &warning_overrides,
        },
        SlicerContext::new(0),
    )
    .await
    .unwrap()
    .warnings;
    let warning = warnings
        .iter()
        .find(|warning| warning.bed_filament.is_some())
        .expect("bed temperature warning");
    assert_eq!(
        warning.bed_filament,
        Some(BedFilamentMismatch {
            plate: 1,
            bed: "Cool Plate".to_owned(),
            filament: 1,
            warning: true,
        })
    );
    assert_eq!(
        warning.message,
        "Plate 1: Cool Plate does not support filament 1\n"
    );
}

#[tokio::test]
async fn default_plate_error_has_no_bed_filament_parameters() {
    let mut session = PlaterSession::load(CANTILEVER.to_vec()).unwrap();
    let overrides =
        ConfigOverrides::from_json(
        br#"{"curr_bed_type":"Default Plate","default_bed_type":"Textured PEI Plate","printer_model":"BL-P001","support_multi_bed_types":"1"}"#,
    )
    .unwrap();
    let error = validate_plater_plate(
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
        message,
        validation,
        ..
    } = &error
    else {
        panic!("expected validation error: {error:?}");
    };
    assert_eq!(*kind, PrintValidationKind::Generic);
    assert_eq!(
        message,
        "curr_bed_type Default Plate has no first-layer temperature"
    );
    assert_eq!(validation.bed_filament(), None);
}
