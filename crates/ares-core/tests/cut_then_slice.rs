use ares_core::{
    ConfigOverrides, CutFrame, CutGroove, CutGrooveCut, CutPlacement, GenerationMetadata,
    PlaterSession, PlaterSlice, SlicerContext,
};

async fn slice_layers(session: &mut PlaterSession) -> Result<(String, String), String> {
    let output = ares_core::slice_plater_plate(
        session,
        PlaterSlice {
            plate: Some(1),
            overrides: &ConfigOverrides::default(),
            validate_print: true,
        },
        GenerationMetadata::deterministic(2026, 11, 12, 0, 0, 0),
        SlicerContext::new(0),
    )
    .await
    .map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&output.gcode);
    let line = |key: &str| {
        text.lines()
            .find(|line| line.contains(key))
            .unwrap_or("-")
            .to_owned()
    };
    Ok((line("total layer number"), line("max_z_height")))
}

fn cut_keep(session: &mut PlaterSession, keep: Option<[bool; 2]>) {
    if let Some(keep) = keep {
        session.cut((0, 0), 5.0, keep, false).unwrap();
    }
}

#[tokio::test]
async fn cut_then_slice_keeps_the_original_heights() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/parity/planar-cut");
    for name in ["cut-prism.3mf", "cut-frustum.3mf"] {
        let bytes = std::fs::read(format!("{folder}/{name}")).unwrap();
        for (keep, layers, height) in [
            (None, "; total layer number: 60", "; max_z_height: 12.05"),
            (
                Some([true, false]),
                "; total layer number: 35",
                "; max_z_height: 7.05",
            ),
            (
                Some([false, true]),
                "; total layer number: 25",
                "; max_z_height: 5.05",
            ),
        ] {
            let mut session = PlaterSession::load(bytes.clone()).unwrap();
            cut_keep(&mut session, keep);
            let actual = slice_layers(&mut session).await.unwrap();
            assert_eq!(
                actual,
                (layers.to_owned(), height.to_owned()),
                "{name} {keep:?}"
            );
        }
    }
}

#[tokio::test]
async fn groove_cut_then_slice_keeps_the_original_header() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/parity/planar-cut/cut-frustum.3mf"
    ))
    .unwrap();
    let mut session = PlaterSession::load(bytes).unwrap();
    session
        .cut_with_groove(
            (0, 0),
            CutFrame {
                center: [135.5, 136.0, 5.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            CutGrooveCut {
                groove: CutGroove {
                    depth: 1.0,
                    width: 4.0,
                    flap_angle_degrees: 60.0,
                    groove_angle_degrees: 0.0,
                    depth_tolerance: 0.1,
                    width_tolerance: 0.1,
                    count: 1,
                    gap: 10.0,
                },
                keep: [true, true],
                placement: CutPlacement::default(),
            },
            false,
        )
        .unwrap();
    let actual = slice_layers(&mut session).await.unwrap();
    assert_eq!(
        actual,
        (
            "; total layer number: 37".to_owned(),
            "; max_z_height: 7.45".to_owned()
        )
    );
}
