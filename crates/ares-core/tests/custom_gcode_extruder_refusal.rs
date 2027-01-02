use ares_core::{
    ConfigOverrides, CustomGCodeInfo, CustomGCodeMode, GenerationMetadata, PlaterSession,
    PlaterSlice, SliceError, SlicerContext,
    gcode_processor::{CustomGCodeItem, CustomGCodeType},
    slice_plater_plate,
};

const PROJECT: &[u8] = include_bytes!("../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");

fn item(kind: CustomGCodeType, extruder: i32) -> CustomGCodeItem {
    CustomGCodeItem {
        print_z: 0.4,
        kind,
        raw_kind: kind.number(),
        extruder,
        color: String::new(),
        extra: String::new(),
    }
}

fn info(mode: CustomGCodeMode, item: CustomGCodeItem) -> CustomGCodeInfo {
    CustomGCodeInfo {
        mode,
        gcodes: vec![item],
    }
}

async fn slice(session: &mut PlaterSession) -> Result<(), SliceError> {
    let overrides = ConfigOverrides::default();
    slice_plater_plate(
        session,
        PlaterSlice {
            plate: None,
            overrides: &overrides,
            validate_print: false,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .map(|_| ())
}

#[tokio::test]
async fn color_and_tool_changes_below_one_extruder_are_refused_only_when_slicing() {
    let mut session = PlaterSession::load(PROJECT.to_vec()).unwrap();
    for (kind, mode) in [
        (CustomGCodeType::ColorChange, CustomGCodeMode::MultiExtruder),
        (CustomGCodeType::ToolChange, CustomGCodeMode::MultiAsSingle),
    ] {
        for extruder in [0, -1] {
            session
                .set_plate_custom_gcodes(0, info(mode, item(kind, extruder)))
                .unwrap();
            let error = slice(&mut session)
                .await
                .expect_err("a non-positive change id must be refused when slicing");
            assert!(
                matches!(
                    error,
                    SliceError::UnsupportedProjectFeature(ref message)
                        if message.contains("extruder < 1")
                ),
                "{kind:?} {extruder}: {error:?}"
            );
        }
    }
    session
        .set_plate_custom_gcodes(
            0,
            info(
                CustomGCodeMode::SingleExtruder,
                item(CustomGCodeType::ColorChange, 0),
            ),
        )
        .unwrap();
    slice(&mut session).await.unwrap();
    session
        .set_plate_custom_gcodes(
            0,
            info(
                CustomGCodeMode::MultiAsSingle,
                item(CustomGCodeType::Custom, -858993460),
            ),
        )
        .unwrap();
    slice(&mut session).await.unwrap();
}
