use super::ROOT;
use ares_core::{
    MtlLookup,
    texture_import::{
        AutoMixMode, ExistingFilament, FilamentKind, TexturePaintingSettings, add_material,
        apply_decomposed_mixed, auto_mix, decompose_dialog_state, do_auto_match,
        face_colors_to_painting, load_obj_textured_mesh, reset_auto_mix,
    },
};

fn settings() -> TexturePaintingSettings {
    TexturePaintingSettings {
        target_colors_num: 0,
        smooth_weight: 0.5,
        ..TexturePaintingSettings::default()
    }
}

fn physical(hex: &str, preset: &str) -> ExistingFilament {
    ExistingFilament {
        color: {
            let hex = hex.trim_start_matches('#');
            let channel = |start: usize| u8::from_str_radix(&hex[start..start + 2], 16).unwrap();
            [
                f32::from(channel(0)) / 255.0,
                f32::from(channel(2)) / 255.0,
                f32::from(channel(4)) / 255.0,
                1.0,
            ]
        },
        hex: hex.to_owned(),
        kind: FilamentKind::ExistingPhysical,
        preset: preset.to_owned(),
        components: Vec::new(),
        ratios: Vec::new(),
    }
}

fn two_filament_existing() -> [ExistingFilament; 2] {
    [
        physical("#0086D6", "Bambu PLA Basic @BBL X1C"),
        physical("#F4EE2A", "Bambu PLA Basic @BBL X1C"),
    ]
}

#[test]
fn auto_mix_four_colours_produces_the_reference_entries() {
    let input = std::fs::read(format!("{ROOT}four_colors.obj")).unwrap();
    let mesh = load_obj_textured_mesh(&input, "four_colors.obj", &|_, _| MtlLookup::Missing)
        .unwrap()
        .unwrap();
    let painted = face_colors_to_painting(&mesh, &settings()).unwrap();
    let existing = two_filament_existing();
    let mut state = do_auto_match(&painted.cluster_colors, &existing, true);
    assert!(auto_mix(&mut state, AutoMixMode::Cmyw));
    assert!(state.auto_mix_applied);
    assert_eq!(state.auto_mix_mode, AutoMixMode::Cmyw);
    assert_eq!(
        state
            .filaments
            .iter()
            .map(|filament| filament.hex.as_str())
            .collect::<Vec<_>>(),
        vec![
            "#0086D6", "#F4EE2A", "#FFFFFF", "#EC008C", "#8A68AA", "#93C241", "#D17C55", "#78BFDC"
        ]
    );
    assert_eq!(
        state
            .filaments
            .iter()
            .map(|filament| filament.kind)
            .collect::<Vec<_>>(),
        vec![
            FilamentKind::ExistingPhysical,
            FilamentKind::ExistingPhysical,
            FilamentKind::NewPhysical,
            FilamentKind::NewPhysical,
            FilamentKind::NewMixed,
            FilamentKind::NewMixed,
            FilamentKind::NewMixed,
            FilamentKind::NewMixed,
        ]
    );
    assert_eq!(
        state
            .filaments
            .iter()
            .map(|filament| filament.components.clone())
            .collect::<Vec<_>>(),
        vec![
            vec![],
            vec![],
            vec![],
            vec![],
            vec![0, 3, 2],
            vec![0, 1, 2],
            vec![3, 1],
            vec![0, 2],
        ]
    );
    assert_eq!(
        state
            .filaments
            .iter()
            .map(|filament| filament.ratios.clone())
            .collect::<Vec<_>>(),
        vec![
            vec![],
            vec![],
            vec![],
            vec![],
            vec![35, 45, 20],
            vec![20, 60, 20],
            vec![35, 65],
            vec![20, 80],
        ]
    );
    assert_eq!(
        state
            .filaments
            .iter()
            .map(|filament| filament.number)
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5, 6, 7, 8]
    );
    assert_eq!(
        state
            .matches
            .iter()
            .map(|matching| matching.filament_index)
            .collect::<Vec<_>>(),
        vec![Some(4), Some(5), Some(6), Some(7)]
    );
}

#[test]
fn reset_auto_mix_restores_the_baseline_match() {
    let input = std::fs::read(format!("{ROOT}four_colors.obj")).unwrap();
    let mesh = load_obj_textured_mesh(&input, "four_colors.obj", &|_, _| MtlLookup::Missing)
        .unwrap()
        .unwrap();
    let painted = face_colors_to_painting(&mesh, &settings()).unwrap();
    let existing = two_filament_existing();
    let baseline = do_auto_match(&painted.cluster_colors, &existing, true);
    let mut state = baseline.clone();
    assert!(auto_mix(&mut state, AutoMixMode::Cmyw));
    let reset = reset_auto_mix(&state, &painted.cluster_colors, &existing, true);
    assert!(!reset.auto_mix_applied);
    assert_eq!(
        reset
            .filaments
            .iter()
            .map(|filament| filament.hex.as_str())
            .collect::<Vec<_>>(),
        baseline
            .filaments
            .iter()
            .map(|filament| filament.hex.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        reset
            .filaments
            .iter()
            .map(|filament| filament.kind)
            .collect::<Vec<_>>(),
        baseline
            .filaments
            .iter()
            .map(|filament| filament.kind)
            .collect::<Vec<_>>()
    );
    assert_eq!(reset.matches.len(), baseline.matches.len());
    assert_eq!(reset.auto_mix_mode, AutoMixMode::Cmyw);
}

#[test]
fn decompose_material_list_uses_the_physical_filaments() {
    let input = std::fs::read(format!("{ROOT}four_colors.obj")).unwrap();
    let mesh = load_obj_textured_mesh(&input, "four_colors.obj", &|_, _| MtlLookup::Missing)
        .unwrap()
        .unwrap();
    let painted = face_colors_to_painting(&mesh, &settings()).unwrap();
    let existing = two_filament_existing();
    let mut state = do_auto_match(&painted.cluster_colors, &existing, true);
    let blue = state
        .matches
        .iter()
        .find(|matching| matching.cluster_color == [0, 0, 255])
        .unwrap()
        .cluster_index;
    let dialog = decompose_dialog_state(&state, blue, None);
    assert_eq!(dialog.preferred_type, "PLA Basic");
    let material = &dialog.modes[0];
    assert!(material.visible);
    assert_eq!(material.matched_color_hex, "#139E78");
    assert_eq!(
        material
            .components
            .iter()
            .map(|component| (
                component.color_hex.as_str(),
                component.ratio,
                component.filament_index
            ))
            .collect::<Vec<_>>(),
        vec![("#0086D6", 80, 1), ("#F4EE2A", 20, 2)]
    );
    assert!(dialog.modes[1].visible);
    assert!(dialog.modes[2].visible);
    assert!(apply_decomposed_mixed(
        &mut state,
        blue,
        dialog.modes[0].mode,
        "PLA Basic"
    ));
    let mixed = state.filaments.len() - 1;
    assert_eq!(state.filaments[mixed].kind, FilamentKind::NewMixed);
    assert_eq!(state.filaments[mixed].hex, "#139E78");
    assert_eq!(state.filaments[mixed].components, vec![0, 1]);
    assert_eq!(state.filaments[mixed].ratios, vec![80, 20]);
    let matching = state
        .matches
        .iter()
        .find(|matching| matching.cluster_index == blue)
        .unwrap();
    assert_eq!(matching.filament_index, Some(mixed));
}

#[test]
fn add_material_adds_a_virtual_physical_and_retargets_the_row() {
    let input = std::fs::read(format!("{ROOT}four_colors.obj")).unwrap();
    let mesh = load_obj_textured_mesh(&input, "four_colors.obj", &|_, _| MtlLookup::Missing)
        .unwrap()
        .unwrap();
    let painted = face_colors_to_painting(&mesh, &settings()).unwrap();
    let existing = two_filament_existing();
    let mut state = do_auto_match(&painted.cluster_colors, &existing, true);
    let blue = state
        .matches
        .iter()
        .find(|matching| matching.cluster_color == [0, 0, 255])
        .unwrap()
        .cluster_index;
    assert!(add_material(&mut state, blue, "#123456"));
    let added = state.filaments.len() - 1;
    assert_eq!(state.filaments[added].kind, FilamentKind::NewPhysical);
    assert_eq!(state.filaments[added].hex, "#123456");
    let matching = state
        .matches
        .iter()
        .find(|matching| matching.cluster_index == blue)
        .unwrap();
    assert_eq!(matching.filament_index, Some(added));
}

#[test]
fn auto_mix_at_the_filament_limit_drops_without_changing_the_mapping() {
    let input = std::fs::read(format!("{ROOT}four_colors.obj")).unwrap();
    let mesh = load_obj_textured_mesh(&input, "four_colors.obj", &|_, _| MtlLookup::Missing)
        .unwrap()
        .unwrap();
    let painted = face_colors_to_painting(&mesh, &settings()).unwrap();
    let existing: Vec<ExistingFilament> = (0..32)
        .map(|index| {
            physical(
                &format!("#{:02X}0000", index + 16),
                "Bambu PLA Basic @BBL X1C",
            )
        })
        .collect();
    let mut state = do_auto_match(&painted.cluster_colors, &existing, true);
    assert!(state.dropped);
    assert_eq!(state.filaments.len(), 32);
    let before = state.clone();
    assert!(!auto_mix(&mut state, AutoMixMode::Cmyw));
    assert!(!state.auto_mix_applied);
    assert!(state.dropped);
    assert_eq!(state.filaments, before.filaments);
    assert_eq!(state.matches, before.matches);
}

#[test]
fn decompose_dialog_warns_when_the_mixed_slot_exceeds_the_limit() {
    let input = std::fs::read(format!("{ROOT}four_colors.obj")).unwrap();
    let mesh = load_obj_textured_mesh(&input, "four_colors.obj", &|_, _| MtlLookup::Missing)
        .unwrap()
        .unwrap();
    let painted = face_colors_to_painting(&mesh, &settings()).unwrap();
    let existing: Vec<ExistingFilament> = (0..32)
        .map(|index| {
            physical(
                &format!("#{:02X}0000", index + 16),
                "Bambu PLA Basic @BBL X1C",
            )
        })
        .collect();
    let state = do_auto_match(&painted.cluster_colors, &existing, true);
    let cluster = state.matches[0].cluster_index;
    let dialog = decompose_dialog_state(&state, cluster, None);
    assert!(dialog.modes[0].visible);
    assert!(!dialog.modes[0].ok);
    assert_eq!(
        dialog.modes[0].warning.as_deref(),
        Some(
            "The material list supports at most 32 colors. After Material List decomposition, the material count would exceed 32. Please delete unused filaments on the main screen before decomposing."
        )
    );
}
