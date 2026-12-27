use ares_core::{
    CustomGCodeInfo, CustomGCodeMode, PlaterSession, SliceError,
    gcode_processor::{CustomGCodeItem, CustomGCodeType},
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

fn info(item: CustomGCodeItem) -> CustomGCodeInfo {
    CustomGCodeInfo {
        mode: CustomGCodeMode::MultiAsSingle,
        gcodes: vec![item],
    }
}

#[test]
fn color_and_tool_changes_below_one_extruder_are_refused() {
    let mut session = PlaterSession::load(PROJECT.to_vec()).unwrap();
    for (kind, extruder) in [
        (CustomGCodeType::ColorChange, 0),
        (CustomGCodeType::ColorChange, -1),
        (CustomGCodeType::ToolChange, 0),
        (CustomGCodeType::ToolChange, -1),
    ] {
        let error = session
            .set_plate_custom_gcodes(0, info(item(kind, extruder)))
            .expect_err("a non-positive change id must be refused");
        assert!(
            matches!(
                error,
                SliceError::UnsupportedProjectFeature(ref message)
                    if message.contains("extruder < 1")
            ),
            "{kind:?} {extruder}: {error:?}"
        );
    }
    session
        .set_plate_custom_gcodes(0, info(item(CustomGCodeType::ColorChange, 1)))
        .unwrap();
    session
        .set_plate_custom_gcodes(0, info(item(CustomGCodeType::Custom, -858993460)))
        .unwrap();
}
