use super::{Axis, fixture_on, golden, matches_reference, native_slice, reference};
use crate::object_emission_cases::belt_print::{
    multi_filament::{configure_filaments, extrudes},
    rejects_project, rewrite_project,
    volumes::{Volume, with_volumes},
};

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const STAGGERED: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/staggered.3mf");
const TWO_PLACEMENTS_SIDE: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-two-placements-side-grid-enforcer.3mf"
);
const TWO_PLACEMENTS_FULL_WIDTH: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-two-placements-full-width-grid-enforcer.3mf"
);
const BLOCKER: Volume = Volume {
    subtype: "support_blocker",
    scale: [0.7, 2.4, 9.0],
    offset: [-1.0, -14.0, -1.0],
    options: &[],
};
const FULL_BLOCKER: Volume = Volume {
    scale: [1.4, 2.4, 9.0],
    ..BLOCKER
};
const ENFORCER: Volume = Volume {
    subtype: "support_enforcer",
    ..BLOCKER
};
const MANUAL: &[(&str, &str)] = &[("support_type", "normal(manual)")];
const DISABLED: &[(&str, &str)] = &[("enable_support", "0")];

#[test]
fn full_blocker_removes_support_from_both_belt_copies() {
    blocker(ACROSS, FULL_BLOCKER, true);
}

#[test]
fn partial_blocker_reduces_support_on_shared_belt_layers() {
    blocker(ACROSS, BLOCKER, false);
}

#[test]
fn partial_blocker_reduces_support_on_staggered_belt_layers() {
    blocker(STAGGERED, BLOCKER, false);
}

#[test]
fn manual_enforcer_adds_support_to_both_copies_on_shared_belt_layers() {
    enforcer(ACROSS, false);
}

#[test]
fn manual_enforcer_adds_support_to_both_copies_on_staggered_belt_layers() {
    enforcer(STAGGERED, false);
}

#[test]
fn manual_enforcer_adds_support_to_one_belt_placement() {
    enforcer(&single_placement(), true);
}

#[test]
fn prints_manual_grid_support_from_two_enforcers_on_stock_ir3_v2() {
    compare_stock_grid_support(
        "stock-ir3-v2-two-grid-enforcers",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-two-grid-enforcers.3mf"
        ),
    );
}

#[test]
fn prints_manual_grid_support_from_one_side_enforcer_on_stock_ir3_v2() {
    compare_stock_grid_support(
        "stock-ir3-v2-side-grid-enforcer",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-side-grid-enforcer.3mf"
        ),
    );
}

#[test]
fn prints_manual_grid_support_from_a_full_width_enforcer_on_stock_ir3_v2() {
    compare_stock_grid_support(
        "stock-ir3-v2-full-width-grid-enforcer",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-full-width-grid-enforcer.3mf"
        ),
    );
}

#[test]
fn prints_side_enforcer_support_on_both_stock_ir3_v2_placements() {
    compare_stock_grid_support_on_both_placements(
        "stock-ir3-v2-two-placements-side-grid-enforcer",
        TWO_PLACEMENTS_SIDE,
    );
}

#[test]
fn prints_full_width_enforcer_support_on_both_stock_ir3_v2_placements() {
    compare_stock_grid_support_on_both_placements(
        "stock-ir3-v2-two-placements-full-width-grid-enforcer",
        TWO_PLACEMENTS_FULL_WIDTH,
    );
}

#[test]
fn prints_two_enforcer_support_on_both_stock_ir3_v2_placements() {
    let Some(runner) = reference() else { return };
    let work = runner
        .work_dir()
        .join("stock-ir3-v2-two-placements-two-grid-enforcers");
    let pair = native_slice(
        &runner,
        &work,
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-two-placements-two-grid-enforcers.3mf"
        ),
    );
    let full_width = native_slice(&runner, &work.join("full-width"), TWO_PLACEMENTS_FULL_WIDTH);
    let normalize = |gcode: &str| {
        golden::normalize_one_generator_line(gcode.as_bytes(), golden::GeneratorKind::Orca).unwrap()
    };
    if let Some(difference) = golden::first_difference(&normalize(&full_width), &normalize(&pair)) {
        panic!("the enforcer pair must match full-width support: {difference}; {work:?}");
    }
    let side = native_slice(&runner, &work.join("side"), TWO_PLACEMENTS_SIDE);
    for (pair_copy, side_copy) in counts(&pair).into_iter().zip(counts(&side)) {
        assert!(pair_copy.walls > 0 && side_copy.walls > 0, "{work:?}");
        assert!(
            pair_copy
                .support
                .into_iter()
                .zip(side_copy.support)
                .all(|(pair_moves, side_moves)| side_moves > 0 && pair_moves > side_moves),
            "expected more support and interface extrusion with the pair: {pair_copy:?} vs {side_copy:?}; {work:?}"
        );
    }
    matches_reference(&pair, &work);
}

fn compare_stock_grid_support_on_both_placements(name: &str, project: &[u8]) {
    super::super::compare_project_with_native(name, project.to_vec(), |native| {
        let copies = counts(native);
        assert!(
            copies
                .iter()
                .all(|copy| copy.walls > 0 && copy.support.into_iter().all(|moves| moves > 0)),
            "expected walls, support, and interface on both placements: {copies:?}"
        );
    });
}

fn compare_stock_grid_support(name: &str, project: &[u8]) {
    super::super::compare_project_with_native(name, project.to_vec(), |native| {
        assert!(
            counts(native)
                .into_iter()
                .any(|copy| copy.support.into_iter().all(|moves| moves > 0)),
            "expected support and interface extrusion"
        );
    });
}

#[test]
fn disabled_enforcer_preserves_both_belt_copies_without_support() {
    disabled(ENFORCER);
}

#[test]
fn disabled_blocker_preserves_both_belt_copies_without_support() {
    disabled(BLOCKER);
}

#[test]
fn support_volumes_require_one_configured_slot() {
    let project = with_volumes(&fixture_on(ACROSS, Axis::X, "0", &[]), &[BLOCKER]);
    let input = rewrite_project(&project, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config = serde_json::from_slice(&bytes).unwrap();
        configure_filaments(&mut config, 2);
        serde_json::to_vec(&config).unwrap()
    });
    rejects_project(Some("volumes"), input);
}

#[test]
fn support_volumes_reject_unwitnessed_active_modes() {
    for (volume, edits) in [
        (BLOCKER, MANUAL),
        (BLOCKER, &[("support_style", "snug")]),
        (BLOCKER, &[("support_type", "tree(auto)")]),
        (
            BLOCKER,
            &[("enable_support", "0"), ("enforce_support_layers", "2")],
        ),
        (BLOCKER, &[("brim_type", "outer_only"), ("brim_width", "4")]),
        (BLOCKER, &[("raft_layers", "2")]),
    ] {
        rejects_project(
            Some("volumes"),
            with_volumes(&fixture_on(ACROSS, Axis::X, "0", edits), &[volume]),
        );
    }
}

#[test]
fn support_volumes_reject_mixed_annotations_and_printable_regions() {
    let project = fixture_on(ACROSS, Axis::X, "0", DISABLED);
    for other in [
        ENFORCER,
        Volume {
            subtype: "modifier_part",
            ..BLOCKER
        },
        Volume {
            subtype: "normal_part",
            ..BLOCKER
        },
    ] {
        rejects_project(Some("volumes"), with_volumes(&project, &[BLOCKER, other]));
    }
}

#[test]
fn prints_a_negative_volume_with_enforcer_support_on_a_single_belt_placement() {
    let input = fixture_on(&single_placement(), Axis::X, "0", MANUAL);
    let cutter = Volume {
        subtype: "negative_part",
        offset: [6.0, -14.0, -1.0],
        ..BLOCKER
    };
    super::super::compare_project_with_native(
        "negative-enforcer-single-placement",
        with_volumes(&input, &[cutter, ENFORCER]),
        |native| {
            let copies = counts(native);
            assert!(
                copies[0].walls > 0 && copies[0].support.into_iter().all(|moves| moves > 0),
                "expected walls, support, and interface on the placement: {copies:?}"
            );
            assert_eq!(copies[1], Extrusions::default(), "unexpected second copy");
        },
    );
}

#[test]
fn prints_a_negative_volume_with_manual_support_on_a_single_belt_placement() {
    let input = fixture_on(&single_placement(), Axis::X, "0", MANUAL);
    for (name, offset) in [
        ("negative-manual-single-placement", [6.0, -14.0, -1.0]),
        ("negative-manual-centered-cutter", [0.0, 0.0, -1.0]),
    ] {
        let cutter = Volume {
            subtype: "negative_part",
            offset,
            ..BLOCKER
        };
        super::super::compare_project_with_native(
            name,
            with_volumes(&input, &[cutter]),
            |native| {
                let copies = counts(native);
                assert!(
                    copies[0].walls > 0,
                    "expected walls on the placement: {copies:?}"
                );
                assert_eq!(copies[1], Extrusions::default(), "unexpected second copy");
            },
        );
    }
}

fn blocker(layout: &[u8], volume: Volume, full: bool) {
    verify(layout, &[], volume, |control, annotated| {
        for (copy, (before, after)) in control.into_iter().zip(annotated).enumerate() {
            for (base, blocked) in before.support.into_iter().zip(after.support) {
                assert!(
                    base > 0 && blocked < base,
                    "blocker ineffective on copy {copy}"
                );
                assert_eq!(blocked == 0, full, "blocker coverage on copy {copy}");
            }
        }
    });
}

fn enforcer(layout: &[u8], single: bool) {
    verify(layout, MANUAL, ENFORCER, |control, annotated| {
        for (copy, (before, after)) in control.into_iter().zip(annotated).enumerate() {
            assert_eq!(before.support, [0; 2], "manual control on copy {copy}");
            if single && copy == 1 {
                assert_eq!(after, Extrusions::default(), "unexpected second copy");
            } else {
                assert!(
                    after.support.into_iter().all(|count| count > 0),
                    "enforcer ineffective on copy {copy}"
                );
            }
        }
    });
}

fn disabled(volume: Volume) {
    verify(ACROSS, DISABLED, volume, |control, annotated| {
        assert_eq!(annotated, control);
        assert!(annotated.iter().all(|copy| copy.support == [0; 2]));
    });
}

fn verify(
    layout: &[u8],
    edits: &[(&str, &str)],
    volume: Volume,
    check: impl FnOnce([Extrusions; 2], [Extrusions; 2]),
) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir();
    let control = fixture_on(layout, Axis::X, "0", edits);
    let input = with_volumes(&control, &[volume]);
    let expected = counts(&native_slice(&runner, &work.join("control"), &control));
    let annotated = native_slice(&runner, work, &input);
    let actual = counts(&annotated);
    assert!(actual[0].walls > 0, "missing first model copy in {work:?}");
    if expected[1].walls > 0 {
        assert!(actual[1].walls > 0, "missing second model copy in {work:?}");
    }
    check(expected, actual);
    matches_reference(&annotated, work);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Extrusions {
    walls: usize,
    support: [usize; 2],
}

fn counts(gcode: &str) -> [Extrusions; 2] {
    assert!(
        gcode
            .lines()
            .any(|line| line.split_ascii_whitespace().next() == Some("M83"))
    );
    let mut copies = [Extrusions::default(); 2];
    let mut role = "";
    let mut x = 0.0;
    for line in gcode
        .lines()
        .take_while(|line| *line != "; CONFIG_BLOCK_START")
    {
        if let Some(tag) = line.strip_prefix(";TYPE:") {
            role = tag;
        }
        if let Some(words) = line.strip_prefix("G1 ")
            && let Some(position) = words
                .split(';')
                .next()
                .unwrap()
                .split_ascii_whitespace()
                .find_map(|word| word.strip_prefix('X')?.parse::<f64>().ok())
        {
            x = position;
        }
        if extrudes(line) {
            let copy = &mut copies[usize::from(x > 110.0)];
            match role {
                "Outer wall" => copy.walls += 1,
                "Support" => copy.support[0] += 1,
                "Support interface" => copy.support[1] += 1,
                _ => (),
            }
        }
    }
    copies
}

fn single_placement() -> Vec<u8> {
    rewrite_project(ACROSS, |name, bytes| {
        let instance = match name {
            "3D/3dmodel.model" => "65 100 0\" printable=",
            "Metadata/model_settings.config" => "key=\"instance_id\" value=\"1\"",
            _ => return bytes,
        };
        let xml = std::str::from_utf8(&bytes).unwrap();
        assert_eq!(xml.matches(instance).count(), 1);
        xml.split_inclusive('\n')
            .filter(|line| !line.contains(instance))
            .collect::<String>()
            .into_bytes()
    })
}
