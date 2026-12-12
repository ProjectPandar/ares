use super::super::{
    hybrid_shelf, hybrid_shelf_two_slots, matches_reference, native_slice, project, reference,
    support_motion, support_motion_in,
};
use super::{lateral_shelves, paint_shelf};

#[tokio::test]
async fn hybrid_painted_blocker_matches_native_with_a_second_used_filament() {
    let two_slots = hybrid_shelf_two_slots("0", "1");
    let second_used = project(&two_slots, &[("solid_infill_filament", "2")], false);
    second_used_matches_native(
        "hybrid-blocker-two-used-filaments",
        &paint_shelf(&second_used, "8"),
    )
    .await;
}

#[tokio::test]
async fn hybrid_painted_blocker_matches_native_with_second_used_interface_filament() {
    let two_slots = hybrid_shelf_two_slots("0", "1");
    let second_used = project(&two_slots, &[("support_interface_filament", "2")], false);
    second_used_matches_native(
        "hybrid-blocker-interface-two-used",
        &paint_shelf(&second_used, "8"),
    )
    .await;
}

#[tokio::test]
async fn hybrid_painted_enforcer_matches_native_with_a_second_used_filament() {
    let two_slots = hybrid_shelf_two_slots("0", "1");
    let second_used = project(&two_slots, &[("solid_infill_filament", "2")], false);
    second_used_matches_native(
        "hybrid-enforcer-two-used-filaments",
        &paint_shelf(&second_used, "4"),
    )
    .await;
}

#[tokio::test]
async fn auto_grid_painted_blocker_matches_native_with_a_second_used_filament() {
    let two_slots = hybrid_shelf_two_slots("0", "1");
    let second_used = project(
        &two_slots,
        &[
            ("support_type", "normal(auto)"),
            ("support_style", "grid"),
            ("solid_infill_filament", "2"),
        ],
        false,
    );
    second_used_matches_native(
        "auto-grid-blocker-two-used-filaments",
        &paint_shelf(&second_used, "8"),
    )
    .await;
}

#[tokio::test]
async fn manual_grid_painted_enforcer_matches_native_with_a_second_used_filament() {
    let two_slots = hybrid_shelf_two_slots("0", "1");
    let second_used = project(
        &two_slots,
        &[
            ("support_type", "normal(manual)"),
            ("support_style", "grid"),
            ("solid_infill_filament", "2"),
        ],
        false,
    );
    second_used_matches_native(
        "manual-grid-enforcer-two-used-filaments",
        &paint_shelf(&second_used, "4"),
    )
    .await;
}

#[tokio::test]
async fn default_painted_blocker_matches_native_with_a_second_used_filament_on_lateral_copies() {
    let two_slots = project(
        &hybrid_shelf_two_slots("1", "1"),
        &[("support_style", "default"), ("solid_infill_filament", "2")],
        false,
    );
    painted_lateral_matches_native(
        "default-blocker-lateral-two-used-filaments",
        &lateral_shelves(&paint_shelf(&two_slots, "8")),
    )
    .await;
}

#[tokio::test]
async fn default_painted_blocker_matches_native_with_an_idle_second_slot_on_lateral_copies() {
    let two_slots = project(
        &hybrid_shelf_two_slots("1", "1"),
        &[("support_style", "default")],
        false,
    );
    painted_lateral_matches_native(
        "default-blocker-lateral-idle-slot",
        &lateral_shelves(&paint_shelf(&two_slots, "8")),
    )
    .await;
}

#[tokio::test]
async fn default_painted_blocker_matches_native_on_lateral_copies_with_one_slot() {
    let one_slot = project(
        &hybrid_shelf("1", "1"),
        &[("support_style", "default")],
        false,
    );
    painted_lateral_matches_native(
        "default-blocker-lateral-one-slot",
        &lateral_shelves(&paint_shelf(&one_slot, "8")),
    )
    .await;
}

#[tokio::test]
async fn default_painted_blocker_matches_native_with_a_second_used_filament_on_one_placement() {
    let two_slots = project(
        &hybrid_shelf_two_slots("1", "1"),
        &[("support_style", "default"), ("solid_infill_filament", "2")],
        false,
    );
    second_used_matches_native(
        "default-blocker-single-two-used-filaments",
        &paint_shelf(&two_slots, "8"),
    )
    .await;
}

async fn painted_lateral_matches_native(scenario: &str, input: &[u8]) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join(scenario);
    let native = native_slice(&runner, &work, input);
    for left in [true, false] {
        let region = |x| (x < 110.0) == left;
        let motion = support_motion_in(&native, region);
        assert!(motion.base_moves > 0, "{work:?}: {motion:?}");
    }
    matches_reference(&native, &work, input).await;
}

async fn second_used_matches_native(scenario: &str, input: &[u8]) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join(scenario);
    let native = native_slice(&runner, &work, input);
    assert!(
        support_motion(&native).base_moves > 0,
        "Native printed no support at {work:?}"
    );
    matches_reference(&native, &work, input).await;
}
