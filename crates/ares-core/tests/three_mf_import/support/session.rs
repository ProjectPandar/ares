use ares_core::{
    ConfigOverrides, GenerationMetadata, LoadStrategy, PlaterSession, PlaterSlice,
    ProfileSliceRequest, SlicerContext,
};
use serde_json::json;

pub async fn imported_model_slices_without_project_reload() {
    let catalog = super::catalog();
    let overrides = ConfigOverrides::default();
    for (name, mask, layer_height, expected_error) in [
        ("other-absent.3mf", 30, 0.27, None),
        ("bambu-modern-absent.3mf", 30, 0.27, None),
        ("bambu-modern-nonempty.3mf", 4, 0.27, None),
        (
            "bambu-modern-nonempty.3mf",
            30,
            0.2,
            Some(
                "Relative extruder addressing requires resetting the extruder position at each layer to prevent loss of floating point accuracy. Add \"G92 E0\" to layer_gcode.",
            ),
        ),
        ("prusa-absent.3mf", 30, 0.27, None),
    ] {
        let input = std::fs::read(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/parity/three-mf-geometry-import")
                .join(name),
        )
        .unwrap();
        let imported = ares_core::import_three_mf(
            &input,
            LoadStrategy::from_bits_retain(mask),
            ProfileSliceRequest {
                filename: name,
                catalog_json: &catalog,
                selection_json: super::SELECTION,
                plate: None,
                overrides: &overrides,
                placement: ares_core::Placement::Center,
            },
        )
        .await
        .unwrap();
        let info = serde_json::to_value(&imported.info).unwrap();
        let mut session = PlaterSession::from_import(imported).unwrap();
        assert_eq!(
            session.project().settings().process.object.layer_height.0,
            layer_height
        );
        let slice = PlaterSlice {
            plate: None,
            overrides: &overrides,
            validate_print: true,
        };
        let initial_result = ares_core::slice_plater_plate(
            &mut session,
            slice,
            GenerationMetadata::default(),
            SlicerContext::new(0),
        )
        .await;
        if let Some(expected_error) = expected_error {
            match initial_result {
                Err(ares_core::SliceError::Validate {
                    kind: ares_core::PrintValidationKind::Generic,
                    message,
                    ..
                }) => {
                    assert_eq!(message, expected_error);
                }
                Err(error) => panic!("unexpected Native validation error: {error}"),
                Ok(_) => panic!("Native accepted sparse project config without layer reset"),
            }
            continue;
        }
        let initial = initial_result.unwrap();
        assert!(!initial.gcode.is_empty());
        assert!(initial.gcode.windows(3).any(|line| line == b"G1 "));
        session.translate_instance(0, 0, [5.0, 7.0, 0.0]).unwrap();
        let edited = ares_core::slice_plater_plate(
            &mut session,
            slice,
            GenerationMetadata::default(),
            SlicerContext::new(0),
        )
        .await
        .unwrap();
        let repeated = ares_core::slice_plater_plate(
            &mut session,
            slice,
            GenerationMetadata::default(),
            SlicerContext::new(0),
        )
        .await
        .unwrap();
        assert_ne!(initial.gcode, edited.gcode);
        assert_eq!(edited.gcode, repeated.gcode);
        let profile_overrides = ConfigOverrides::from_json(br#"{"layer_height":"0.19"}"#).unwrap();
        let profile_slice = ares_core::slice_plater_with_profiles(
            &mut session,
            ProfileSliceRequest {
                filename: name,
                catalog_json: &catalog,
                selection_json: super::SELECTION,
                plate: None,
                overrides: &profile_overrides,
                placement: ares_core::Placement::None,
            },
            true,
            GenerationMetadata::default(),
            SlicerContext::new(0),
        )
        .await
        .unwrap();
        assert_ne!(edited.gcode, profile_slice.gcode);
        let artifacts = super::artifact_root().join(format!("session-{mask}-{name}"));
        std::fs::create_dir_all(&artifacts).unwrap();
        std::fs::write(artifacts.join("initial.gcode"), &initial.gcode).unwrap();
        std::fs::write(artifacts.join("edited.gcode"), &edited.gcode).unwrap();
        std::fs::write(
            artifacts.join("selected-profile.gcode"),
            &profile_slice.gcode,
        )
        .unwrap();
        std::fs::write(
            artifacts.join("import.json"),
            serde_json::to_vec_pretty(
                &json!({"info": info, "layer_height": layer_height, "repeat_identical": true}),
            )
            .unwrap(),
        )
        .unwrap();
    }
}
