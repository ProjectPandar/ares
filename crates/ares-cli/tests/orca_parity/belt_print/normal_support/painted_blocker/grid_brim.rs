use super::super::{
    Axis,
    brim::{ACROSS, OUTER_BRIM, positive_extrusions_for_role, update_position},
    fixture_on,
};
use super::{
    SnugPaint, extract_extrusions, matches_reference, native_slice, paint_snug, reference,
    single_placement,
};
use crate::object_emission_cases::belt_print::rewrite_project;

const PAIR_X_BOUNDARIES: &[f64] = &[105.0];
const THREE_X_BOUNDARIES: &[f64] = &[87.5, 132.5];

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
    let painted = extrusion_by_copy(&native, PAIR_X_BOUNDARIES);
    let unpainted = extrusion_by_copy(&control, PAIR_X_BOUNDARIES);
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
    let painted = extrusion_by_copy(&native, PAIR_X_BOUNDARIES);
    let unpainted = extrusion_by_copy(&control, PAIR_X_BOUNDARIES);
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

#[test]
fn prints_a_painted_grid_blocker_without_brim_on_three_lateral_belt_copies() {
    assert_painted_grid_trio("belt-grid-three-blocker-only", SnugPaint::Blocker);
}

#[test]
fn prints_automatic_grid_with_painted_enforcer_only_on_three_lateral_belt_copies() {
    assert_painted_grid_trio("belt-grid-three-enforcer-only", SnugPaint::Enforcer);
}

#[test]
fn prints_unpainted_automatic_grid_without_brim_on_three_lateral_belt_copies() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-grid-three-unpainted");
    let native = native_slice(&runner, &work, &three_grid_copies());
    unbrimmed_trio_support(&native, &work);
    matches_reference(&native, &work);
}

fn assert_painted_grid_trio(case: &str, paint: SnugPaint) {
    let Some(runner) = reference() else { return };
    let project = three_grid_copies();
    let control_work = runner.work_dir().join("belt-grid-three-unpainted-native");
    let control = native_slice(&runner, &control_work, &project);
    let work = runner.work_dir().join(case);
    let native = native_slice(&runner, &work, &paint_snug(&project, paint));
    let unpainted = unbrimmed_trio_support(&control, &control_work);
    let painted = unbrimmed_trio_support(&native, &work);
    for (copy, (painted, unpainted)) in painted.into_iter().zip(unpainted).enumerate() {
        assert!(
            painted.support_moves != unpainted.support_moves,
            "paint must change Native support base on copy {copy} at {work:?}"
        );
    }
    matches_reference(&native, &work);
}

fn three_grid_copies() -> Vec<u8> {
    let pair = fixture_on(ACROSS, Axis::X, "0", &[]);
    rewrite_project(&pair, |name, bytes| {
        let (tag, marker, edits) = match name {
            "3D/3dmodel.model" => (
                "<item ",
                r#"65 100 0" printable"#,
                [
                    ("65 100 0", "110 100 0"),
                    ("00000011-b1ec", "00000012-b1ec"),
                ],
            ),
            "Metadata/model_settings.config" => (
                "<model_instance>",
                r#"key="instance_id" value="1""#,
                [
                    (
                        r#"key="instance_id" value="1""#,
                        r#"key="instance_id" value="2""#,
                    ),
                    (
                        r#"key="identify_id" value="15""#,
                        r#"key="identify_id" value="16""#,
                    ),
                ],
            ),
            _ => return bytes,
        };
        let xml = String::from_utf8(bytes).unwrap();
        assert_eq!(xml.matches(tag).count(), 2);
        let mut lines = xml
            .split_inclusive('\n')
            .filter(|line| line.contains(marker));
        let second = lines.next().unwrap();
        assert!(second.contains(tag) && second.ends_with('\n') && lines.next().is_none());
        let mut third = second.to_owned();
        for (old, new) in edits {
            assert_eq!(third.matches(old).count(), 1);
            third = third.replacen(old, new, 1);
        }
        assert!(!xml.contains(&third));
        xml.replacen(second, &format!("{second}{third}"), 1)
            .into_bytes()
    })
}

fn unbrimmed_trio_support(gcode: &str, work: &std::path::Path) -> Vec<CopyExtrusion> {
    // The three remapped copies are centered at X65, X110, and X155.
    let copies = extrusion_by_copy(gcode, THREE_X_BOUNDARIES);
    for (copy, extrusion) in copies.iter().enumerate() {
        assert!(
            !extrusion.support_moves.is_empty() && extrusion.interface > 0,
            "missing Native support on copy {copy} at {work:?}"
        );
        assert_eq!(extrusion.brim, 0, "copy {copy} at {work:?}");
    }
    copies
}

#[derive(Default)]
struct CopyExtrusion {
    support_moves: Vec<[f64; 4]>,
    interface: usize,
    brim: usize,
}

fn extrusion_by_copy(gcode: &str, x_boundaries: &[f64]) -> Vec<CopyExtrusion> {
    let mut copies: Vec<_> = (0..=x_boundaries.len())
        .map(|_| CopyExtrusion::default())
        .collect();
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
                let copy = &mut copies[x_boundaries.partition_point(|&boundary| x >= boundary)];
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
