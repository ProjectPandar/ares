use ares_core::{
    ConfigOverrides, FilamentTarget, GenerationMetadata, PlateValidationOutcome, PlaterSession,
    PlaterSlice, PlaterValidation, SlicerContext, slice_plater_plate, validate_plater_plate,
};

const TWO_EXTRUDER: &[u8] =
    include_bytes!("../../../tests/parity/prime-tower-warning/two-extruder.3mf");
const J1_TWO_TOOLS: &[u8] =
    include_bytes!("../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");

fn overrides(json: &str) -> ConfigOverrides {
    let json = format!(
        "{{\"print_sequence\":\"by layer\",\"enable_prime_tower\":\"0\",{}",
        &json[1..]
    );
    ConfigOverrides::from_json(json.as_bytes()).unwrap()
}

async fn validate(session: &PlaterSession, overrides: &ConfigOverrides) -> PlateValidationOutcome {
    validate_plater_plate(
        session,
        PlaterValidation {
            plate: Some(1),
            overrides,
        },
        SlicerContext::new(0),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn pla_and_petg_mixture_warns_unless_the_tool_changer_separates_nozzles() {
    let session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let outcome = validate(&session, &overrides(r#"{"filament_type":["PLA","PETG"]}"#)).await;
    assert_eq!(
        outcome.placement.plate.pla_petg_mixed.as_deref(),
        Some(
            "PLA and PETG filaments detected in the mixture. Adjust parameters according to the Wiki to ensure print quality."
        )
    );
    let outcome = validate(&session, &overrides(r#"{"filament_type":["PLA","PLA"]}"#)).await;
    assert_eq!(outcome.placement.plate.pla_petg_mixed, None);
    let outcome = validate(
        &session,
        &overrides(r#"{"filament_type":["PLA","PETG"],"machine_tool_change_time":"1"}"#),
    )
    .await;
    assert_eq!(outcome.placement.plate.pla_petg_mixed, None);
}

#[tokio::test]
async fn used_filaments_follow_plate_membership_not_the_printable_switch() {
    let mut unprintable = PlaterSession::load(J1_TWO_TOOLS.to_vec()).unwrap();
    unprintable.set_printable(&[1], false).unwrap();
    let outcome = validate(
        &unprintable,
        &overrides(r#"{"filament_type":["PLA","PETG"]}"#),
    )
    .await;
    assert!(
        outcome.placement.plate.pla_petg_mixed.is_some(),
        "{:?}",
        outcome.placement
    );

    let mut outside = PlaterSession::load(J1_TWO_TOOLS.to_vec()).unwrap();
    outside
        .translate_instance(1, 0, [1000.0, 0.0, 0.0])
        .unwrap();
    let outcome = validate(&outside, &overrides(r#"{"filament_type":["PLA","PETG"]}"#)).await;
    assert_eq!(outcome.placement.plate.pla_petg_mixed, None);
}

#[tokio::test]
async fn single_extruder_mixed_risk_keeps_an_unprintable_object() {
    let mut session = PlaterSession::load(J1_TWO_TOOLS.to_vec()).unwrap();
    session.set_printable(&[0], false).unwrap();
    let outcome = validate(
        &session,
        &overrides(r#"{"nozzle_diameter":["0.4"],"filament_is_mixed":["1","0"]}"#),
    )
    .await;
    assert!(
        outcome
            .placement
            .plate
            .single_extruder_mixed_filament
            .is_some()
    );
}

#[tokio::test]
async fn pva_with_petg_mixture_warns_only_for_the_conflicting_pair() {
    let session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let outcome = validate(&session, &overrides(r#"{"filament_type":["PVA","PETG"]}"#)).await;
    assert_eq!(
        outcome
            .placement
            .plate
            .mixture_filament_incompatible
            .as_deref(),
        Some("Mixing PVA with PETG in printing is not recommended.\n")
    );
    let outcome = validate(&session, &overrides(r#"{"filament_type":["PVA","PLA"]}"#)).await;
    assert_eq!(outcome.placement.plate.mixture_filament_incompatible, None);
}

#[tokio::test]
async fn single_extruder_mixed_filament_risk_requires_one_nozzle_and_a_mixed_used_slot() {
    let session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let outcome = validate(
        &session,
        &overrides(r#"{"nozzle_diameter":["0.4"],"filament_is_mixed":["1","0"]}"#),
    )
    .await;
    assert_eq!(
        outcome
            .placement
            .plate
            .single_extruder_mixed_filament
            .as_deref(),
        Some(
            "Printing mixed-color filament on a single-extruder printer requires frequent filament changes and flushing, which may significantly increase waste and the risk of nozzle / waste-chute clogging."
        )
    );
    let outcome = validate(
        &session,
        &overrides(r#"{"nozzle_diameter":["0.4","0.4"],"filament_is_mixed":["1","0"]}"#),
    )
    .await;
    assert_eq!(outcome.placement.plate.single_extruder_mixed_filament, None);
    let outcome = validate(
        &session,
        &overrides(r#"{"nozzle_diameter":["0.4"],"filament_is_mixed":["0","0"]}"#),
    )
    .await;
    assert_eq!(outcome.placement.plate.single_extruder_mixed_filament, None);
}

#[tokio::test]
async fn flushing_volume_zero_warns_only_with_flushing_buttons_and_two_used_filaments() {
    let session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let outcome = validate(
        &session,
        &overrides(
            r#"{"single_extruder_multi_material":"1","flush_volumes_matrix":["0","0","10","0"],"flush_multiplier":["1"]}"#,
        ),
    )
    .await;
    assert_eq!(
        outcome.placement.plate.flushing_volume_zero.as_deref(),
        Some(
            "Partial flushing volume set to 0. Multi-color printing may cause color mixing in models. Please readjust flushing settings."
        )
    );
    let outcome = validate(
        &session,
        &overrides(
            r#"{"single_extruder_multi_material":"1","flush_volumes_matrix":["0","10","10","0"],"flush_multiplier":["1"]}"#,
        ),
    )
    .await;
    assert_eq!(outcome.placement.plate.flushing_volume_zero, None);
    let outcome = validate(
        &session,
        &overrides(
            r#"{"single_extruder_multi_material":"0","flush_volumes_matrix":["0","0","10","0"],"flush_multiplier":["1"]}"#,
        ),
    )
    .await;
    assert_eq!(outcome.placement.plate.flushing_volume_zero, None);
}

#[tokio::test]
async fn manual_grouping_filament_printable_names_the_nozzle_and_blocks_slicing() {
    let mut session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    session
        .set_plate_filament_grouping(0, "Manual", Some(vec![2, 2]))
        .unwrap();
    let overrides = overrides(r#"{"filament_printable":["1","2"],"filament_type":["PLA","PLA"]}"#);
    let outcome = validate(&session, &overrides).await;
    assert_eq!(
        outcome.placement.plate.filament_printable.as_deref(),
        Some("The right nozzle cannot print PLA.")
    );
    let error = slice_plater_plate(
        &mut session,
        PlaterSlice {
            plate: Some(1),
            overrides: &overrides,
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("The right nozzle cannot print PLA.")
    );

    session
        .set_plate_filament_grouping(0, "Manual", Some(vec![1, 2]))
        .unwrap();
    let outcome = validate(&session, &overrides).await;
    assert_eq!(outcome.placement.plate.filament_printable, None);
}

#[tokio::test]
async fn nozzle_filament_incompatible_warns_for_the_selected_preset_and_nozzle() {
    let session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let outcome = validate(
        &session,
        &overrides(
            r#"{"filament_settings_id":["Bambu PLA Silk @BBL H2D","Snapmaker J1 PLA"],"nozzle_diameter":["0.6"],"nozzle_volume_type":["Standard"]}"#,
        ),
    )
    .await;
    assert_eq!(
        outcome
            .placement
            .plate
            .nozzle_filament_incompatible
            .as_deref(),
        Some(
            "It is not recommended to print the following filament with 0.6mm Standard nozzle: Bambu PLA Silk\n"
        )
    );
    let outcome = validate(
        &session,
        &overrides(
            r#"{"filament_settings_id":["Bambu PLA Silk @BBL H2D","Bambu PLA Aero @BBL H2D"],"nozzle_diameter":["0.6"],"nozzle_volume_type":["Standard"]}"#,
        ),
    )
    .await;
    assert_eq!(
        outcome
            .placement
            .plate
            .nozzle_filament_incompatible
            .as_deref(),
        Some(
            "It is not recommended to print the following filaments with 0.6mm Standard nozzle: Bambu PLA Aero,Bambu PLA Silk\n"
        )
    );
    let outcome = validate(
        &session,
        &overrides(
            r#"{"filament_settings_id":["Bambu PLA Silk @BBL H2D","Snapmaker J1 PLA"],"nozzle_diameter":["0.4"],"nozzle_volume_type":["Standard"]}"#,
        ),
    )
    .await;
    assert_eq!(outcome.placement.plate.nozzle_filament_incompatible, None);
}

#[tokio::test]
async fn mixed_filament_broken_reports_invalid_or_mismatched_components() {
    let mut session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let unused = overrides(
        r##"{"flush_volumes_matrix":["0","280","280","280","0","280","280","280","0","0","280","280","280","0","280","280","280","0"],"flush_volumes_vector":["140","140","140","140","140","140"],"filament_colour":["#F2754E","#0000FF","#00FF00"],"filament_type":["PLA","PLA","PLA"],"filament_is_mixed":["0","0","1"],"filament_mixed_components":["","","1,3"],"filament_mixed_sublayer_ratios":["","","0.5,0.5"],"filament_settings_id":["Snapmaker J1 PLA","Snapmaker J1 PLA","Snapmaker J1 PLA"]}"##,
    );
    let outcome = validate(&session, &unused).await;
    assert_eq!(
        outcome.placement.plate.mixed_filament_broken.as_deref(),
        Some(
            "Mixed filament has invalid or mismatched components. Please re-edit affected entries."
        )
    );
    assert!(!outcome.placement.plate.mixed_filament_broken_used);
    slice_plater_plate(
        &mut session,
        PlaterSlice {
            plate: Some(1),
            overrides: &unused,
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();

    let mut used = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let object_id = used.project().objects()[0].id();
    used.set_filament(
        &[FilamentTarget {
            object: object_id,
            volume: None,
        }],
        (3, 3),
    )
    .unwrap();
    let outcome = validate(&used, &unused).await;
    assert!(outcome.placement.plate.mixed_filament_broken_used);
    let error = slice_plater_plate(
        &mut used,
        PlaterSlice {
            plate: Some(1),
            overrides: &unused,
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Mixed filament has invalid or mismatched components."),
        "{error:?}"
    );

    let outcome = validate(
        &session,
        &overrides(
            r##"{"filament_colour":["#F2754E","#0000FF","#00FF00"],"filament_type":["PLA","PETG","PLA"],"filament_is_mixed":["0","0","1"],"filament_mixed_components":["","","1,2"],"filament_mixed_sublayer_ratios":["","","0.5,0.5"],"filament_settings_id":["Snapmaker J1 PLA","Snapmaker J1 PLA","Snapmaker J1 PLA"]}"##,
        ),
    )
    .await;
    assert_eq!(
        outcome.placement.plate.mixed_filament_broken.as_deref(),
        Some(
            "Mixed filament has invalid or mismatched components. Please re-edit affected entries."
        )
    );
    let outcome = validate(
        &session,
        &overrides(
            r##"{"filament_colour":["#F2754E","#0000FF","#00FF00"],"filament_type":["PLA","PLA","PLA"],"filament_is_mixed":["0","0","1"],"filament_mixed_components":["","","1,2"],"filament_mixed_sublayer_ratios":["","","0.5,0.5"],"filament_settings_id":["Snapmaker J1 PLA","Snapmaker J1 PLA","Snapmaker J1 PLA"]}"##,
        ),
    )
    .await;
    assert_eq!(outcome.placement.plate.mixed_filament_broken, None);
}

#[tokio::test]
async fn mixed_pla_support_filament_is_broken() {
    let session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let outcome = validate(
        &session,
        &overrides(
            r##"{"filament_colour":["#F2754E","#0000FF","#00FF00"],"filament_type":["PLA","PLA","PLA"],"filament_is_support":["1","0","0"],"filament_is_mixed":["0","0","1"],"filament_mixed_components":["","","1,2"],"filament_mixed_sublayer_ratios":["","","0.5,0.5"],"filament_settings_id":["Snapmaker J1 PLA","Snapmaker J1 PLA","Snapmaker J1 PLA"]}"##,
        ),
    )
    .await;
    assert_eq!(
        outcome.placement.plate.mixed_filament_broken.as_deref(),
        Some(
            "Mixed filament has invalid or mismatched components. Please re-edit affected entries."
        )
    );
}

#[tokio::test]
async fn mixed_broken_blocks_used_mix_without_notice_with_one_physical_filament() {
    let mut used = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let object_id = used.project().objects()[0].id();
    used.set_filament(
        &[FilamentTarget {
            object: object_id,
            volume: None,
        }],
        (2, 2),
    )
    .unwrap();
    let overrides = overrides(
        r##"{"filament_colour":["#F2754E","#0000FF"],"filament_type":["PLA","PLA"],"filament_is_mixed":["0","1"],"filament_mixed_components":["","1,2"],"filament_mixed_sublayer_ratios":["","0.5,0.5"],"filament_settings_id":["Snapmaker J1 PLA","Snapmaker J1 PLA"]}"##,
    );
    let outcome = validate(&used, &overrides).await;
    assert_eq!(outcome.placement.plate.mixed_filament_broken, None);
    assert!(outcome.placement.plate.mixed_filament_broken_used);
    let error = slice_plater_plate(
        &mut used,
        PlaterSlice {
            plate: Some(1),
            overrides: &overrides,
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Mixed filament has invalid or mismatched components."),
        "{error:?}"
    );
}

#[tokio::test]
async fn support_petg_with_project_gfs00_id_is_not_pla_s_for_mixed_consistency() {
    let session = PlaterSession::load(TWO_EXTRUDER.to_vec()).unwrap();
    let outcome = validate(
        &session,
        &overrides(
            r##"{"filament_colour":["#F2754E","#0000FF","#00FF00"],"filament_type":["PETG","PETG","PLA"],"filament_is_support":["1","0","0"],"filament_ids":["GFS00","GFS00","GFS00"],"filament_is_mixed":["0","0","1"],"filament_mixed_components":["","","1,2"],"filament_mixed_sublayer_ratios":["","","0.5,0.5"],"filament_settings_id":["Snapmaker J1 PLA","Snapmaker J1 PLA","Snapmaker J1 PLA"]}"##,
        ),
    )
    .await;
    assert_eq!(outcome.placement.plate.mixed_filament_broken, None);
}
