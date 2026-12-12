use super::paint_underside;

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

#[path = "grid_brim/two_lines.rs"]
mod two_lines;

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
        assert!(painted.brim_moves.is_empty(), "copy {copy} at {work:?}");
    }
    matches_reference(&native, &work);
}

#[test]
fn prints_automatic_grid_with_mixed_paint_on_two_lateral_belt_copies() {
    let Some(runner) = reference() else { return };
    let project = fixture_on(ACROSS, Axis::X, "0", &[]);
    let work = runner.work_dir().join("belt-grid-mixed-painted-copies");
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Mixed));
    let mixed = unbrimmed_support_by_copy(&native, &work, PAIR_X_BOUNDARIES);
    for (case, paint) in [
        (
            "belt-grid-mixed-vs-blocker-native",
            Some(SnugPaint::Blocker),
        ),
        (
            "belt-grid-mixed-vs-enforcer-native",
            Some(SnugPaint::Enforcer),
        ),
        ("belt-grid-mixed-vs-unpainted-native", None),
    ] {
        let control_work = runner.work_dir().join(case);
        let control_project = paint.map(|paint| paint_snug(&project, paint));
        let control = native_slice(
            &runner,
            &control_work,
            control_project.as_deref().unwrap_or(&project),
        );
        let control = unbrimmed_support_by_copy(&control, &control_work, PAIR_X_BOUNDARIES);
        for (copy, (mixed, control)) in mixed.iter().zip(control).enumerate() {
            assert!(
                mixed.support_moves != control.support_moves,
                "mixed Native paint must change support base on copy {copy} vs {case} at {work:?}"
            );
        }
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
        assert_eq!(
            !painted.brim_moves.is_empty(),
            with_brim,
            "copy {copy} at {work:?}"
        );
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
    unbrimmed_support_by_copy(&native, &work, THREE_X_BOUNDARIES);
    matches_reference(&native, &work);
}

fn assert_painted_grid_trio(case: &str, paint: SnugPaint) {
    let Some(runner) = reference() else { return };
    let project = three_grid_copies();
    let control_work = runner.work_dir().join("belt-grid-three-unpainted-native");
    let control = native_slice(&runner, &control_work, &project);
    let work = runner.work_dir().join(case);
    let native = native_slice(&runner, &work, &paint_snug(&project, paint));
    let unpainted = unbrimmed_support_by_copy(&control, &control_work, THREE_X_BOUNDARIES);
    let painted = unbrimmed_support_by_copy(&native, &work, THREE_X_BOUNDARIES);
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

fn unbrimmed_support_by_copy(
    gcode: &str,
    work: &std::path::Path,
    x_boundaries: &[f64],
) -> Vec<CopyExtrusion> {
    let copies = extrusion_by_copy(gcode, x_boundaries);
    assert_unbrimmed_support(&copies, work);
    copies
}

fn assert_unbrimmed_support(copies: &[CopyExtrusion], work: &std::path::Path) {
    for (copy, extrusion) in copies.iter().enumerate() {
        assert!(
            !extrusion.support_moves.is_empty() && extrusion.interface > 0,
            "missing Native support on copy {copy} at {work:?}"
        );
        assert!(extrusion.brim_moves.is_empty(), "copy {copy} at {work:?}");
    }
}

#[derive(Default)]
struct CopyExtrusion {
    support_moves: Vec<[f64; 4]>,
    interface: usize,
    brim_moves: Vec<[f64; 4]>,
}

fn extrusion_by_copy(gcode: &str, x_boundaries: &[f64]) -> Vec<CopyExtrusion> {
    extrusion_by_copy_in_rows(gcode, x_boundaries, None)
}

fn extrusion_by_copy_in_rows(
    gcode: &str,
    x_boundaries: &[f64],
    row_boundary: Option<f64>,
) -> Vec<CopyExtrusion> {
    let columns = x_boundaries.len() + 1;
    let rows = 1 + usize::from(row_boundary.is_some());
    let mut copies: Vec<_> = (0..rows * columns)
        .map(|_| CopyExtrusion::default())
        .collect();
    let (mut role, mut relative_e) = ("", false);
    let mut xyz = [f64::NAN; 3];
    let mut layer_z = f64::NAN;
    for line in gcode
        .lines()
        .take_while(|line| *line != "; CONFIG_BLOCK_START")
    {
        if let Some(kind) = line.strip_prefix(";TYPE:") {
            role = kind;
        }
        if row_boundary.is_some()
            && let Some(height) = line.strip_prefix(";Z:")
        {
            layer_z = height.parse().unwrap();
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
                let row = row_boundary.map_or(0, |boundary| {
                    assert!(layer_z.is_finite());
                    usize::from(layer_z >= boundary)
                });
                let column = x_boundaries.partition_point(|&boundary| x >= boundary);
                let copy = &mut copies[row * columns + column];
                match role {
                    "Support" => copy.support_moves.push([x, y, z, extrusion]),
                    "Support interface" => copy.interface += 1,
                    "Brim" => copy.brim_moves.push([x, y, z, extrusion]),
                    _ => unreachable!(),
                }
            }
            _ => (),
        }
    }
    copies
}

#[test]
fn painted_blocker_reduces_grid_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let project = single_placement(&[]);
    let control_work = runner.work_dir().join("belt-grid-unpainted-control");
    let control = native_slice(&runner, &control_work, &project);
    let control_support = extract_extrusions(&control);

    let painted_work = runner.work_dir().join("belt-grid-painted-blocker");
    let painted = native_slice(&runner, &painted_work, &paint_underside(&project));
    let painted_support = extract_extrusions(&painted);
    assert!(
        !painted_support.base.is_empty() && painted_support.base.len() < control_support.base.len(),
        "the painted blocker should reduce Grid support at {painted_work:?}"
    );
    assert!(
        !painted_support.interface.is_empty()
            && painted_support.interface.len() < control_support.interface.len(),
        "the painted blocker should reduce support interface at {painted_work:?}"
    );
    matches_reference(&control, &control_work);
    matches_reference(&painted, &painted_work);
}
