//! Upstream parity tests for the pause/custom-G-code colorprint flag in
//! `libvgcode/src/Layers.cpp` (`update_colorprint_options`, v2.5.5).
use ares_vgcode::{GCodeExtrusionRole, Layers, MoveType, PathVertex};

fn layers_of(moves: &[(u32, MoveType)]) -> Layers {
    let mut layers = Layers::default();
    for (id, &(layer, move_type)) in moves.iter().enumerate() {
        let mut vertex = PathVertex {
            layer_id: layer,
            position: [0.0, 0.0, 0.2 * (layer + 1) as f32],
            move_type,
            ..Default::default()
        };
        if move_type == MoveType::Extrude {
            vertex.role = GCodeExtrusionRole::ExternalPerimeter;
        }
        layers.update(&vertex, id as u32);
    }
    layers
}

#[test]
fn pause_or_custom_gcode_between_extrusions_of_one_tool_is_unknown() {
    for option in [MoveType::PausePrint, MoveType::CustomGCode] {
        for next in [
            MoveType::Travel,
            MoveType::Retract,
            MoveType::Unretract,
            MoveType::Extrude,
        ] {
            let layers = layers_of(&[
                (0, MoveType::Extrude),
                (0, option),
                (0, next),
                (0, MoveType::Extrude),
            ]);
            assert!(
                layers.layer_contains_colorprint_options(0),
                "{option:?} {next:?}"
            );
        }
    }
}

#[test]
fn pause_or_custom_gcode_at_filament_change_keeps_filament_colors() {
    for option in [MoveType::PausePrint, MoveType::CustomGCode] {
        let layers = layers_of(&[
            (0, MoveType::Extrude),
            (0, MoveType::ToolChange),
            (0, MoveType::Travel),
            (0, MoveType::Unretract),
            (0, option),
            (0, MoveType::Extrude),
        ]);
        assert!(!layers.layer_contains_colorprint_options(0), "{option:?}");
        let layers = layers_of(&[
            (0, MoveType::Extrude),
            (0, option),
            (0, MoveType::Travel),
            (0, MoveType::ToolChange),
            (0, MoveType::Extrude),
        ]);
        assert!(!layers.layer_contains_colorprint_options(0), "{option:?}");
    }
}

#[test]
fn pause_with_first_tool_change_before_first_extrusion_keeps_colors() {
    let layers = layers_of(&[
        (0, MoveType::ToolChange),
        (0, MoveType::Travel),
        (0, MoveType::PausePrint),
        (0, MoveType::Extrude),
    ]);
    assert!(!layers.layer_contains_colorprint_options(0));
}

#[test]
fn pause_at_end_of_layer_belongs_to_next_tool_change() {
    let layers = layers_of(&[
        (0, MoveType::Extrude),
        (0, MoveType::PausePrint),
        (1, MoveType::ToolChange),
        (1, MoveType::Extrude),
    ]);
    assert!(!layers.layer_contains_colorprint_options(0));
    assert!(!layers.layer_contains_colorprint_options(1));
}

#[test]
fn tool_change_before_preceding_extrusion_does_not_cover_pause() {
    let layers = layers_of(&[
        (0, MoveType::ToolChange),
        (0, MoveType::Extrude),
        (0, MoveType::PausePrint),
        (0, MoveType::Extrude),
    ]);
    assert!(layers.layer_contains_colorprint_options(0));
}

#[test]
fn only_the_pause_at_a_tool_change_is_part_of_it() {
    let layers = layers_of(&[
        (0, MoveType::Extrude),
        (0, MoveType::PausePrint),
        (0, MoveType::Extrude),
        (0, MoveType::PausePrint),
        (0, MoveType::ToolChange),
        (0, MoveType::Extrude),
    ]);
    assert!(layers.layer_contains_colorprint_options(0));
}
