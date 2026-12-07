use super::super::{
    Axis,
    brim::{ACROSS, OUTER_BRIM, positive_extrusions_for_role, update_position},
    fixture_on,
};
use super::{
    SnugPaint, extract_extrusions, matches_reference, native_slice, paint_snug, reference,
    single_placement,
};

#[test]
fn prints_outer_brim_with_a_painted_grid_blocker_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let project = single_placement(OUTER_BRIM);
    let control_work = runner.work_dir().join("belt-grid-unpainted-native-brim");
    let control = native_slice(&runner, &control_work, &project);
    let work = runner
        .work_dir()
        .join("belt-grid-painted-blocker-outer-brim");
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Blocker));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    let painted_brim = positive_extrusions_for_role(&native, "Brim");
    let unpainted_brim = positive_extrusions_for_role(&control, "Brim");
    assert!(painted_brim > 0 && unpainted_brim > 0);
    assert_ne!(
        painted_brim, unpainted_brim,
        "the blocker changes Native brim extrusion"
    );
    matches_reference(&native, &work);
}

#[test]
fn prints_a_painted_grid_blocker_without_brim_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-grid-painted-blocker-no-brim");
    let project = single_placement(&[("brim_type", "no_brim"), ("brim_width", "0")]);
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Blocker));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    assert_eq!(positive_extrusions_for_role(&native, "Brim"), 0);
    matches_reference(&native, &work);
}

#[test]
fn prints_automatic_grid_with_painted_enforcer_only_on_two_lateral_belt_copies() {
    let Some(runner) = reference() else { return };
    let project = fixture_on(ACROSS, Axis::X, "0", &[]);
    let control_work = runner
        .work_dir()
        .join("belt-grid-two-copies-unpainted-native");
    let control = native_slice(&runner, &control_work, &project);
    let work = runner.work_dir().join("belt-grid-painted-enforcer-copies");
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Enforcer));
    let painted = extrusion_by_copy(&native);
    let unpainted = extrusion_by_copy(&control);
    for (copy, (painted, unpainted)) in painted.into_iter().zip(unpainted).enumerate() {
        assert!(
            !painted.support_moves.is_empty() && painted.interface > 0,
            "copy {copy} at {work:?}"
        );
        assert!(
            !unpainted.support_moves.is_empty(),
            "unpainted copy {copy} at {control_work:?}"
        );
        assert!(
            painted.support_moves != unpainted.support_moves,
            "enforcer must change support base on copy {copy} at {work:?}"
        );
        assert_eq!(painted.brim, 0, "copy {copy} at {work:?}");
    }
    matches_reference(&native, &work);
}

#[test]
fn prints_outer_brim_with_a_painted_grid_blocker_on_two_lateral_belt_copies() {
    assert_painted_grid_copies("belt-grid-painted-blocker-outer-brim-copies", true);
}

#[test]
fn prints_a_painted_grid_blocker_without_brim_on_two_lateral_belt_copies() {
    assert_painted_grid_copies("belt-grid-painted-blocker-no-brim-copies", false);
}

fn assert_painted_grid_copies(case: &str, with_brim: bool) {
    let Some(runner) = reference() else { return };
    let project = fixture_on(
        ACROSS,
        Axis::X,
        "0",
        if with_brim { OUTER_BRIM } else { &[] },
    );
    let work = runner.work_dir().join(case);
    let control = native_slice(
        &runner,
        &runner.work_dir().join("unpainted-copies"),
        &project,
    );
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Blocker));
    let painted = extrusion_by_copy(&native);
    let unpainted = extrusion_by_copy(&control);
    for (copy, (painted, unpainted)) in painted.into_iter().zip(unpainted).enumerate() {
        assert!(
            !painted.support_moves.is_empty() && painted.interface > 0,
            "copy {copy} at {work:?}"
        );
        assert!(
            painted.interface < unpainted.interface,
            "blocker must reduce interface on copy {copy} at {work:?}"
        );
        assert_eq!(painted.brim > 0, with_brim, "copy {copy} at {work:?}");
    }
    matches_reference(&native, &work);
}

#[derive(Default)]
struct CopyExtrusion {
    support_moves: Vec<[f64; 4]>,
    interface: usize,
    brim: usize,
}

fn extrusion_by_copy(gcode: &str) -> [CopyExtrusion; 2] {
    let mut copies = <[CopyExtrusion; 2]>::default();
    let (mut role, mut relative_e) = ("", false);
    let mut xyz = [f64::NAN; 3];
    for line in gcode
        .lines()
        .take_while(|line| *line != "; CONFIG_BLOCK_START")
    {
        if let Some(kind) = line.strip_prefix(";TYPE:") {
            role = kind;
        }
        let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
        let Some(command) = words.next() else {
            continue;
        };
        match command {
            "M82" | "M83" => relative_e = command == "M83",
            "G0" | "G1" | "G92" => {
                let old = xyz;
                let extrusion = update_position(words, &mut xyz);
                if command != "G1"
                    || extrusion <= 0.0
                    || old == xyz
                    || !matches!(role, "Support" | "Support interface" | "Brim")
                {
                    continue;
                }
                let [x, y, z] = xyz;
                assert!(relative_e && x.is_finite());
                // The two copies of the across fixture lie on opposite sides of remapped X105.
                let copy = &mut copies[usize::from(x >= 105.0)];
                match role {
                    "Support" => copy.support_moves.push([x, y, z, extrusion]),
                    "Support interface" => copy.interface += 1,
                    "Brim" => copy.brim += 1,
                    _ => unreachable!(),
                }
            }
            _ => (),
        }
    }
    copies
}
