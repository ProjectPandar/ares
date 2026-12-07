use super::{
    ACROSS, Axis, CopyExtrusion, OUTER_BRIM, PAIR_X_BOUNDARIES, SnugPaint,
    assert_unbrimmed_support, extrusion_by_copy, extrusion_by_copy_in_rows, fixture_on,
    matches_reference, native_slice, paint_snug, reference, rewrite_project,
    unbrimmed_support_by_copy,
};

// The isolated rows' Native support layer-Z bands end at 78.56 and start at 103.74.
const ROW_Z_BOUNDARY: f64 = 91.0;

#[test]
fn prints_painted_grid_blocker_on_two_lateral_belt_lines() {
    let Some(runner) = reference() else { return };
    let project = grid_rows(true);
    let control_work = runner.work_dir().join("belt-grid-2x2-unpainted-native");
    let control = native_slice(&runner, &control_work, &project);
    let work = runner.work_dir().join("belt-grid-2x2-blocker-only");
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Blocker));
    let unpainted = extrusion_by_copy_in_rows(&control, PAIR_X_BOUNDARIES, Some(ROW_Z_BOUNDARY));
    let painted = extrusion_by_copy_in_rows(&native, PAIR_X_BOUNDARIES, Some(ROW_Z_BOUNDARY));
    assert_unbrimmed_support(&unpainted, &control_work);
    assert_unbrimmed_support(&painted, &work);
    for (copy, (painted, unpainted)) in painted.into_iter().zip(unpainted).enumerate() {
        assert!(
            painted.support_moves != unpainted.support_moves,
            "blocker must change Native support base on copy {copy} at {work:?}"
        );
    }
    matches_reference(&native, &work);
}

#[test]
fn prints_unpainted_grid_on_two_lateral_belt_lines() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-grid-2x2-unpainted");
    let native = native_slice(&runner, &work, &grid_rows(true));
    let copies = extrusion_by_copy_in_rows(&native, PAIR_X_BOUNDARIES, Some(ROW_Z_BOUNDARY));
    assert_unbrimmed_support(&copies, &work);
    matches_reference(&native, &work);
}

#[test]
fn prints_painted_grid_blocker_on_an_offset_lateral_belt_line() {
    let Some(runner) = reference() else { return };
    let project = paint_snug(&grid_rows(false), SnugPaint::Blocker);
    let work = runner.work_dir().join("belt-grid-second-row-blocker-only");
    let native = native_slice(&runner, &work, &project);
    unbrimmed_support_by_copy(&native, &work, PAIR_X_BOUNDARIES);
    matches_reference(&native, &work);
}

#[test]
fn prints_painted_grid_enforcer_on_two_lateral_belt_lines() {
    assert_painted_grid_rows(
        "belt-grid-2x2-enforcer-only",
        SnugPaint::Enforcer,
        &[("unpainted", None)],
    );
}

#[test]
fn prints_mixed_painted_grid_on_two_lateral_belt_lines() {
    assert_painted_grid_rows(
        "belt-grid-2x2-mixed",
        SnugPaint::Mixed,
        &[
            ("unpainted", None),
            ("blocker-only", Some(SnugPaint::Blocker)),
            ("enforcer-only", Some(SnugPaint::Enforcer)),
        ],
    );
}

fn assert_painted_grid_rows(case: &str, paint: SnugPaint, controls: &[(&str, Option<SnugPaint>)]) {
    let Some(runner) = reference() else { return };
    let project = grid_rows(true);
    let work = runner.work_dir().join(case);
    let native = native_slice(&runner, &work, &paint_snug(&project, paint));
    let painted = extrusion_by_copy_in_rows(&native, PAIR_X_BOUNDARIES, Some(ROW_Z_BOUNDARY));
    assert_unbrimmed_support(&painted, &work);
    for &(state, control_paint) in controls {
        let control_work = runner.work_dir().join(format!("{case}-vs-{state}"));
        let control_project = match control_paint {
            Some(paint) => paint_snug(&project, paint),
            None => project.clone(),
        };
        let control = native_slice(&runner, &control_work, &control_project);
        let copies = extrusion_by_copy_in_rows(&control, PAIR_X_BOUNDARIES, Some(ROW_Z_BOUNDARY));
        assert_unbrimmed_support(&copies, &control_work);
        for (copy, (painted, control)) in painted.iter().zip(copies).enumerate() {
            assert!(
                painted.support_moves != control.support_moves,
                "paint must change Native support base on copy {copy} versus {state} at {work:?}"
            );
        }
    }
    matches_reference(&native, &work);
}

#[test]
fn prints_painted_grid_enforcer_on_the_first_lateral_belt_line() {
    assert_painted_grid_row(
        "belt-grid-first-row-enforcer-only",
        SnugPaint::Enforcer,
        false,
    );
}

#[test]
fn prints_painted_grid_enforcer_on_an_offset_lateral_belt_line() {
    assert_painted_grid_row(
        "belt-grid-second-row-enforcer-only",
        SnugPaint::Enforcer,
        true,
    );
}

#[test]
fn prints_mixed_painted_grid_on_the_first_lateral_belt_line() {
    assert_painted_grid_row("belt-grid-first-row-mixed", SnugPaint::Mixed, false);
}

#[test]
fn prints_mixed_painted_grid_on_an_offset_lateral_belt_line() {
    assert_painted_grid_row("belt-grid-second-row-mixed", SnugPaint::Mixed, true);
}

fn assert_painted_grid_row(case: &str, paint: SnugPaint, offset: bool) {
    let Some(runner) = reference() else { return };
    let project = if offset {
        grid_rows(false)
    } else {
        fixture_on(ACROSS, Axis::X, "0", &[])
    };
    let work = runner.work_dir().join(case);
    let native = native_slice(&runner, &work, &paint_snug(&project, paint));
    unbrimmed_support_by_copy(&native, &work, PAIR_X_BOUNDARIES);
    matches_reference(&native, &work);
}

#[test]
fn prints_outer_brim_with_unpainted_grid_on_two_lateral_belt_lines() {
    let Some(runner) = reference() else { return };
    let project = grid_rows_with_edits(true, OUTER_BRIM);
    let work = runner.work_dir().join("belt-grid-2x2-unpainted-outer-brim");
    let native = native_slice(&runner, &work, &project);
    let copies = extrusion_by_copy_in_rows(&native, PAIR_X_BOUNDARIES, Some(ROW_Z_BOUNDARY));
    assert_brimmed_support(&copies, &work);
    matches_reference(&native, &work);
}

#[test]
fn prints_outer_brim_with_a_painted_grid_blocker_on_two_lateral_belt_lines() {
    let Some(runner) = reference() else { return };
    let project = grid_rows_with_edits(true, OUTER_BRIM);
    let control_work = runner
        .work_dir()
        .join("belt-grid-2x2-unpainted-outer-brim-native");
    let control = native_slice(&runner, &control_work, &project);
    let work = runner.work_dir().join("belt-grid-2x2-blocker-outer-brim");
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Blocker));
    let unpainted = extrusion_by_copy_in_rows(&control, PAIR_X_BOUNDARIES, Some(ROW_Z_BOUNDARY));
    let painted = extrusion_by_copy_in_rows(&native, PAIR_X_BOUNDARIES, Some(ROW_Z_BOUNDARY));
    assert_brimmed_support(&unpainted, &control_work);
    assert_brimmed_support(&painted, &work);
    for (copy, (painted, unpainted)) in painted.into_iter().zip(unpainted).enumerate() {
        assert!(
            painted.support_moves != unpainted.support_moves,
            "blocker must change Native support base on copy {copy} at {work:?}"
        );
        assert!(
            painted.brim_moves != unpainted.brim_moves,
            "blocker must change Native brim on copy {copy} at {work:?}"
        );
    }
    matches_reference(&native, &work);
}

#[test]
fn prints_outer_brim_with_a_painted_grid_blocker_on_an_offset_lateral_belt_line() {
    let Some(runner) = reference() else { return };
    let project = paint_snug(&grid_rows_with_edits(false, OUTER_BRIM), SnugPaint::Blocker);
    let work = runner
        .work_dir()
        .join("belt-grid-second-row-blocker-outer-brim");
    let native = native_slice(&runner, &work, &project);
    let copies = extrusion_by_copy(&native, PAIR_X_BOUNDARIES);
    assert_brimmed_support(&copies, &work);
    matches_reference(&native, &work);
}

#[test]
fn prints_outer_brim_with_painted_grid_enforcers_on_two_lateral_belt_lines() {
    assert_brimmed_grid_paint("belt-grid-2x2-enforcer-outer-brim", SnugPaint::Enforcer);
}

#[test]
fn prints_outer_brim_with_mixed_grid_paint_on_two_lateral_belt_lines() {
    assert_brimmed_grid_paint("belt-grid-2x2-mixed-outer-brim", SnugPaint::Mixed);
}

fn assert_brimmed_grid_paint(case: &str, paint: SnugPaint) {
    let Some(runner) = reference() else { return };
    let project = grid_rows_with_edits(true, OUTER_BRIM);
    let control_work = runner
        .work_dir()
        .join("belt-grid-2x2-unpainted-outer-brim-native");
    let control = native_slice(&runner, &control_work, &project);
    let work = runner.work_dir().join(case);
    let native = native_slice(&runner, &work, &paint_snug(&project, paint));
    let unpainted = extrusion_by_copy_in_rows(&control, PAIR_X_BOUNDARIES, Some(ROW_Z_BOUNDARY));
    let painted = extrusion_by_copy_in_rows(&native, PAIR_X_BOUNDARIES, Some(ROW_Z_BOUNDARY));
    assert_brimmed_support(&unpainted, &control_work);
    assert_brimmed_support(&painted, &work);
    for (copy, (painted, unpainted)) in painted.iter().zip(&unpainted).enumerate() {
        assert!(
            painted.support_moves != unpainted.support_moves,
            "paint must change Native support base on copy {copy} at {work:?}"
        );
    }
    matches_reference(&native, &work);
}

fn assert_brimmed_support(copies: &[CopyExtrusion], work: &std::path::Path) {
    for (copy, extrusion) in copies.iter().enumerate() {
        assert!(
            !extrusion.support_moves.is_empty() && extrusion.interface > 0,
            "missing Native support on copy {copy} at {work:?}"
        );
        assert!(
            !extrusion.brim_moves.is_empty(),
            "missing Native brim on copy {copy} at {work:?}"
        );
    }
}

fn grid_rows(keep_first: bool) -> Vec<u8> {
    grid_rows_with_edits(keep_first, &[])
}

fn grid_rows_with_edits(keep_first: bool, edits: &[(&str, &str)]) -> Vec<u8> {
    let pair = fixture_on(ACROSS, Axis::X, "0", edits);
    rewrite_project(&pair, |name, bytes| {
        let tag = match name {
            "3D/3dmodel.model" => "<item ",
            "Metadata/model_settings.config" if keep_first => "<model_instance>",
            _ => return bytes,
        };
        let xml = String::from_utf8(bytes).unwrap();
        let entries: Vec<_> = xml
            .split_inclusive('\n')
            .filter(|line| line.contains(tag))
            .collect();
        assert_eq!(entries.len(), 2);
        let mut rewritten = xml.clone();
        for (index, line) in entries.into_iter().enumerate() {
            assert!(line.ends_with('\n'));
            let offset = offset_row_entry(name, line, index, keep_first);
            assert!(!rewritten.contains(&offset));
            let replacement = if keep_first {
                format!("{line}{offset}")
            } else {
                offset
            };
            rewritten = replace_once(&rewritten, line, &replacement);
        }
        assert_eq!(
            rewritten.matches(tag).count(),
            if keep_first { 4 } else { 2 }
        );
        rewritten.into_bytes()
    })
}

fn offset_row_entry(name: &str, line: &str, index: usize, keep_first: bool) -> String {
    if name == "3D/3dmodel.model" {
        let moved = replace_once(line, " 100 0\" printable", " 175 0\" printable");
        return if keep_first {
            replace_once(
                &moved,
                &format!("000000{}-b1ec", 10 + index),
                &format!("000000{}-b1ec", 12 + index),
            )
        } else {
            moved
        };
    }
    let instance = replace_once(
        line,
        &format!("instance_id\" value=\"{index}\""),
        &format!("instance_id\" value=\"{}\"", index + 2),
    );
    replace_once(
        &instance,
        &format!("identify_id\" value=\"{}\"", index + 14),
        &format!("identify_id\" value=\"{}\"", index + 16),
    )
}

fn replace_once(source: &str, from: &str, to: &str) -> String {
    assert_eq!(source.matches(from).count(), 1, "expected one {from:?}");
    source.replacen(from, to, 1)
}
