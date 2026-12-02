use ares_core::{
    LayerHeightEditAction, LayerHeightEditStamp, LayerHeightProfileEdit, PlaterSession,
};

const DOME: &[u8] = include_bytes!("../../../tests/parity/object-layer-profiles/dome.3mf");

fn open(session: &mut PlaterSession) {
    session
        .edit_layer_height_profile(0, LayerHeightProfileEdit::BrushStart, &Default::default())
        .unwrap();
}

#[test]
fn the_fixed_dome_texture_colors_realized_layers_and_marks_their_edges() {
    let mut session = PlaterSession::load(DOME.to_vec()).unwrap();
    open(&mut session);
    let texture = session.layer_height_brush_texture(0).unwrap();
    let [detail, plain] = &texture.levels;
    let rgba = |bytes: &[u8], cell: usize| bytes[cell * 4..][..4].to_vec();
    assert_eq!(texture.cells, 1200);
    assert_eq!(rgba(&plain.rgba, 300), [236, 235, 235, 255]);
    assert_ne!(rgba(&plain.rgba, 0), rgba(&plain.rgba, 300));
    assert_eq!(detail.rgba[0], 112);
    assert_eq!(detail.rgba[4 * 30], 247);
    assert_eq!(detail.rgba[3], 255);
}

#[test]
fn draft_texture_changes_before_acceptance_and_discard_restores_it() {
    let mut session = PlaterSession::load(DOME.to_vec()).unwrap();
    open(&mut session);
    let before = session.layer_height_brush_texture(0).unwrap();
    session
        .edit_layer_height_profile(
            0,
            LayerHeightProfileEdit::BrushStamp(LayerHeightEditStamp {
                action: LayerHeightEditAction::Decrease,
                z: 3.0,
                delta: 0.05,
                band_width: 2.0,
            }),
            &Default::default(),
        )
        .unwrap();
    let draft = session.layer_height_brush_texture(0).unwrap();
    assert_ne!(draft.levels[0].rgba, before.levels[0].rgba);
    assert_ne!(draft.levels[1].rgba, before.levels[1].rgba);

    session
        .edit_layer_height_profile(0, LayerHeightProfileEdit::BrushDiscard, &Default::default())
        .unwrap();
    open(&mut session);
    let restored = session.layer_height_brush_texture(0).unwrap();
    assert_eq!(restored.levels[0].rgba, before.levels[0].rgba);
    assert_eq!(restored.levels[1].rgba, before.levels[1].rgba);
}

#[test]
fn both_texture_levels_repeat_the_next_rows_first_cell_for_filtering() {
    let mut session = PlaterSession::load(DOME.to_vec()).unwrap();
    session.scale_instance(0, 0, [1.0, 1.0, 2.0]).unwrap();
    open(&mut session);
    let texture = session.layer_height_brush_texture(0).unwrap();
    for level in &texture.levels {
        assert!(level.height > 1);
        let boundary = level.width * 4;
        assert_eq!(
            level.rgba[boundary - 4..boundary],
            level.rgba[boundary..boundary + 4]
        );
        assert_eq!(level.rgba[boundary + 3], 255);
    }
}
