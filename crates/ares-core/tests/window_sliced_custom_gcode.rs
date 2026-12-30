use std::io::{Cursor, Read};

use ares_core::{
    ConfigOverrides, CustomGCodeInfo, CustomGCodeMode, GenerationMetadata, PlaterSession,
    PlaterSlice, SlicerContext, WindowSliceSnapshot,
    gcode_processor::{CustomGCodeItem, CustomGCodeType},
    slice_plater_plate,
};

const PROJECT: &[u8] = include_bytes!("../../../tests/parity/custom-gcode-overview/two-plates.3mf");

#[tokio::test]
async fn sliced_export_writes_current_custom_gcodes_of_every_chosen_plate() {
    let mut session = PlaterSession::load(PROJECT.to_vec()).unwrap();
    let overrides = ConfigOverrides::default();
    for plate in [1u32, 2] {
        if plate == 2 {
            session
                .set_plate_custom_gcodes(
                    1,
                    CustomGCodeInfo {
                        mode: CustomGCodeMode::MultiAsSingle,
                        gcodes: vec![CustomGCodeItem {
                            print_z: 0.4,
                            kind: CustomGCodeType::PausePrint,
                            raw_kind: CustomGCodeType::PausePrint.number(),
                            extruder: 1,
                            color: String::new(),
                            extra: "M117 PAUSE_PLATE_TWO".into(),
                        }],
                    },
                )
                .unwrap();
        }
        let mut output = slice_plater_plate(
            &mut session,
            PlaterSlice {
                plate: Some(plate),
                overrides: &overrides,
                validate_print: false,
            },
            GenerationMetadata::default(),
            SlicerContext::new(0),
        )
        .await
        .unwrap();
        let snapshot = WindowSliceSnapshot::take_from(&mut output).expect("slice archive");
        session.store_window_slice(plate, snapshot);
    }
    let bytes = session
        .export_gcode_3mf(
            &overrides,
            vec![(1, b"; plate 1\n".to_vec()), (2, b"; plate 2\n".to_vec())],
        )
        .unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("Metadata/custom_gcode_per_layer.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let plate2 = xml
        .split("<plate>")
        .find(|part| part.contains("<plate_info id=\"2\"/>"))
        .unwrap_or_else(|| panic!("plate 2 entry missing: {xml}"));
    assert!(plate2.contains("type=\"1\""), "{xml}");
    assert!(plate2.contains("extra=\"M117 PAUSE_PLATE_TWO\""), "{xml}");
}
