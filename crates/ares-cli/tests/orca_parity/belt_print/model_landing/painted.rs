use super::{
    assert_no_support, assert_support_rejected, hybrid_shelf, hybrid_shelf_two_slots,
    landing_motion, matches_reference, native_slice, project, reference, rewrite_project,
    support_motion,
};

#[tokio::test]
async fn hybrid_lands_on_the_belt_shelf_with_a_painted_blocker() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let work = root.join("hybrid-painted-landing");
    let unpainted = hybrid_shelf("0", "1");
    let painted = paint_shelf(&unpainted, "8");
    let native = native_slice(&runner, &work, &painted);
    let control = native_slice(&runner, &root.join("hybrid-unpainted"), &unpainted);
    let plate = native_slice(
        &runner,
        &root.join("hybrid-painted-plate"),
        &paint_shelf(&hybrid_shelf("1", "1"), "8"),
    );
    let before = support_motion(&control);
    let after = support_motion(&native);
    assert!(after.shelf && after.right, "{work:?}: {after:?}");
    assert_eq!(landing_motion(&plate), (false, true), "{work:?}");
    assert!(
        after.base_moves < before.base_moves && after.interface_moves < before.interface_moves,
        "Native blocker did not reduce base and interface motion: {before:?} -> {after:?} at {work:?}"
    );
    matches_reference(&native, &work, &painted).await;
}

#[tokio::test]
async fn hybrid_lands_on_the_belt_shelf_with_a_painted_enforcer() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let work = root.join("hybrid-painted-enforcer-landing");
    let unpainted = hybrid_shelf("0", "1");
    let enforcer = paint_shelf(&unpainted, "4");
    let unpainted_work = root.join("hybrid-enforcer-unpainted");
    let off_work = root.join("hybrid-painted-enforcer-off");
    let disabled = paint_shelf(&hybrid_shelf("0", "0"), "4");
    let native = native_slice(&runner, &work, &enforcer);
    let control = native_slice(&runner, &unpainted_work, &unpainted);
    let off = native_slice(&runner, &off_work, &disabled);
    let plate = native_slice(
        &runner,
        &root.join("hybrid-painted-enforcer-plate"),
        &paint_shelf(&hybrid_shelf("1", "1"), "4"),
    );
    let before = support_motion(&control);
    let after = support_motion(&native);
    assert!(after.shelf && after.right, "{work:?}: {after:?}");
    assert!(
        after.base_moves > 0 && after.interface_moves > 0,
        "{work:?}"
    );
    assert!(
        after.base_moves != before.base_moves || after.interface_moves != before.interface_moves,
        "Native enforcer did not change support motion: {before:?} -> {after:?} at {work:?}"
    );
    assert_no_support(&off);
    assert_eq!(landing_motion(&plate), (false, true), "{work:?}");
    matches_reference(&control, &unpainted_work, &unpainted).await;
    matches_reference(&off, &off_work, &disabled).await;
    matches_reference(&native, &work, &enforcer).await;
}

#[tokio::test]
async fn disabled_hybrid_does_not_print_support_on_the_painted_belt_shelf() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("hybrid-painted-off");
    let input = paint_shelf(&hybrid_shelf("0", "0"), "8");
    let native = native_slice(&runner, &work, &input);
    assert_no_support(&native);
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn plate_only_hybrid_with_a_painted_blocker_still_prints_on_the_x45_belt() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("hybrid-painted-x45-plate");
    let input = paint_shelf(
        &project(
            &hybrid_shelf("1", "1"),
            &[("belt_slice_rotation_angle", "45")],
            false,
        ),
        "8",
    );
    let native = native_slice(&runner, &work, &input);
    let motion = support_motion(&native);
    assert!(
        motion.base_moves > 0 && motion.interface_moves > 0,
        "{work:?}"
    );
    matches_reference(&native, &work, &input).await;
}

#[test]
fn hybrid_rejects_other_painted_x30_belt_layouts() {
    let root = crate::artifacts::root_from_env().unwrap();
    let two_slots = hybrid_shelf_two_slots("0", "1");
    let second_used = project(&two_slots, &[("solid_infill_filament", "2")], false);
    for (case, input) in [
        (
            "hybrid-enforcer-plate",
            paint_shelf(&hybrid_shelf("1", "1"), "4"),
        ),
        (
            "hybrid-blocker-plate",
            paint_shelf(&hybrid_shelf("1", "1"), "8"),
        ),
        ("hybrid-blocker-idle-slot", paint_shelf(&two_slots, "8")),
        (
            "hybrid-blocker-two-used-filaments",
            paint_shelf(&second_used, "8"),
        ),
    ] {
        assert_support_rejected(&root, case, &input);
    }
}

fn paint_shelf(input: &[u8], state: &str) -> Vec<u8> {
    rewrite_project(input, |name, bytes| {
        if name != "3D/Objects/cube10.stl_1.model" {
            return bytes;
        }
        let model = String::from_utf8(bytes).unwrap();
        let face = r#"<triangle v1="14" v2="16" v3="19"/>"#;
        assert_eq!(model.matches(face).count(), 1);
        assert!(!model.contains("paint_supports="));
        model
            .replacen(
                face,
                &format!(r#"<triangle v1="14" v2="16" v3="19" paint_supports="{state}"/>"#),
                1,
            )
            .into_bytes()
    })
}
