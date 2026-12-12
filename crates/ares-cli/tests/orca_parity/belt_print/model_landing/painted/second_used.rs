use super::super::{
    hybrid_shelf_two_slots, matches_reference, native_slice, project, reference, support_motion,
};
use super::paint_shelf;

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
