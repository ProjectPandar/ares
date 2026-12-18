//! Batched `ViewerImpl::set_visibility` must produce the same final state as
//! the one-at-a-time role/option toggle sequence.

use ares_vgcode::{
    GCodeExtrusionRole, GCodeInputData, MoveType, OptionType, PathVertex, ViewerImpl,
};

fn vertex(move_type: MoveType, role: GCodeExtrusionRole, layer_id: u32) -> PathVertex {
    PathVertex {
        move_type,
        role,
        layer_id,
        ..Default::default()
    }
}

fn fixture() -> ViewerImpl {
    let vertices = vec![
        vertex(MoveType::Travel, GCodeExtrusionRole::None, 0),
        vertex(MoveType::ColorChange, GCodeExtrusionRole::None, 0),
        vertex(MoveType::Seam, GCodeExtrusionRole::None, 0),
        vertex(MoveType::ToolChange, GCodeExtrusionRole::None, 1),
        vertex(MoveType::Extrude, GCodeExtrusionRole::Perimeter, 1),
        vertex(MoveType::Seam, GCodeExtrusionRole::None, 1),
        vertex(MoveType::Unretract, GCodeExtrusionRole::None, 1),
    ];
    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices,
        spiral_vase_mode: true,
        ..Default::default()
    });
    viewer
}

fn visibility(
    viewer: &ViewerImpl,
) -> ([bool; GCodeExtrusionRole::COUNT], [bool; OptionType::COUNT]) {
    let mut roles = [false; GCodeExtrusionRole::COUNT];
    for role in GCodeExtrusionRole::ALL {
        roles[role.index()] = viewer.is_extrusion_role_visible(role);
    }
    let mut options = [false; OptionType::COUNT];
    for option in OptionType::ALL {
        options[option.index()] = viewer.is_option_visible(option);
    }
    (roles, options)
}

#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    full: [usize; 2],
    enabled: [usize; 2],
    visible: [usize; 2],
    segments: Vec<u32>,
    options: Vec<u32>,
}

fn snapshot(viewer: &mut ViewerImpl) -> Snapshot {
    Snapshot {
        full: viewer.get_view_full_range(),
        enabled: viewer.get_view_enabled_range(),
        visible: viewer.get_view_visible_range(),
        segments: viewer.enabled_segments().to_vec(),
        options: viewer.enabled_options().to_vec(),
    }
}

fn apply_old_sequence(
    viewer: &mut ViewerImpl,
    roles: [bool; GCodeExtrusionRole::COUNT],
    options: [bool; OptionType::COUNT],
) {
    for role in GCodeExtrusionRole::ALL {
        if viewer.is_extrusion_role_visible(role) != roles[role.index()] {
            viewer.toggle_extrusion_role_visibility(role);
        }
    }
    for option in OptionType::ALL {
        if viewer.is_option_visible(option) != options[option.index()] {
            viewer.toggle_option_visibility(option);
        }
    }
}

fn compare_flips(base: &ViewerImpl, label: &str) {
    let (base_roles, base_options) = visibility(base);
    let bits = GCodeExtrusionRole::COUNT + OptionType::COUNT;
    let mut targets = Vec::new();
    for first in 0..bits {
        let mut target = (base_roles, base_options);
        flip(&mut target, first);
        targets.push(target);
        for second in first + 1..bits {
            let mut target = (base_roles, base_options);
            flip(&mut target, first);
            flip(&mut target, second);
            targets.push(target);
        }
    }
    assert_eq!(targets.len(), bits + bits * (bits - 1) / 2);
    for (index, (roles, options)) in targets.into_iter().enumerate() {
        let mut expected = base.clone();
        apply_old_sequence(&mut expected, roles, options);
        let mut actual = base.clone();
        actual.set_visibility(roles, options);
        assert_eq!(
            snapshot(&mut actual),
            snapshot(&mut expected),
            "{label}: target {index} roles {roles:?} options {options:?}"
        );
        assert_eq!(
            visibility(&actual),
            visibility(&expected),
            "{label}: visibility {index}"
        );
    }
}

fn flip(
    (roles, options): &mut ([bool; GCodeExtrusionRole::COUNT], [bool; OptionType::COUNT]),
    bit: usize,
) {
    if bit < GCodeExtrusionRole::COUNT {
        roles[bit] = !roles[bit];
    } else {
        options[bit - GCodeExtrusionRole::COUNT] = !options[bit - GCodeExtrusionRole::COUNT];
    }
}

#[test]
fn batched_visibility_matches_sequential_toggles_for_single_and_double_flips() {
    let base = fixture();
    compare_flips(&base, "top layer off");
    let mut top_layer = base;
    top_layer.toggle_top_layer_only_view_range();
    compare_flips(&top_layer, "top layer on");
}
