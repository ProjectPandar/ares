use super::super::organic_support::CANTILEVER;
use super::{
    assert_no_support, hybrid_shelf, hybrid_shelf_two_slots, matches_reference, native_slice,
    painted::{lateral_shelves, paint_shelf_facets},
    project, reference, support_motion, support_motion_in,
};

#[tokio::test]
async fn organic_tree_can_rest_on_the_model_at_x45() {
    compare_x45_model_rest("organic").await;
}

#[tokio::test]
async fn default_tree_can_rest_on_the_model_at_x45() {
    compare_x45_model_rest("default").await;
}

#[tokio::test]
async fn disabling_x45_organic_support_suppresses_model_rest() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("organic-x45-off");
    let input = project(
        CANTILEVER,
        &[
            ("belt_slice_rotation_angle", "45"),
            ("support_on_build_plate_only", "0"),
            ("enable_support", "0"),
        ],
        false,
    );
    let native = native_slice(&runner, &work, &input);
    assert_no_support(&native);
    matches_reference(&native, &work, &input).await;
}

async fn compare_x45_model_rest(style: &str) {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let work = root.join(format!("{style}-x45-model"));
    let plate_work = root.join(format!("{style}-x45-plate"));
    let plate = project(
        CANTILEVER,
        &[
            ("belt_slice_rotation_angle", "45"),
            ("support_style", style),
            ("support_on_build_plate_only", "1"),
        ],
        false,
    );
    let input = project(&plate, &[("support_on_build_plate_only", "0")], false);
    let native = native_slice(&runner, &work, &input);
    let native_plate = native_slice(&runner, &plate_work, &plate);
    let model_motion = support_motion(&native);
    let plate_motion = support_motion(&native_plate);
    assert!(
        model_motion.base_moves > 0 && model_motion.interface_moves > 0,
        "missing Native base or interface extrusion in {work:?}: {model_motion:?}"
    );
    assert!(
        plate_motion.base_moves > 0 && plate_motion.interface_moves == 0,
        "unexpected Native plate-only extrusion in {plate_work:?}: {plate_motion:?}"
    );
    matches_reference(&native_plate, &plate_work, &plate).await;
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn default_tree_lands_on_each_unpainted_lateral_belt_copy() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let work = root.join("default-bare-pair-landing");
    let plate_work = root.join("default-bare-pair-plate");
    let landing = lateral_shelves(&project(
        &hybrid_shelf("0", "1"),
        &[("support_style", "default")],
        false,
    ));
    let plate = project(&landing, &[("support_on_build_plate_only", "1")], false);
    let native = native_slice(&runner, &work, &landing);
    let native_plate = native_slice(&runner, &plate_work, &plate);
    for left in [true, false] {
        let region = |x| (x < 110.0) == left;
        let landing = support_motion_in(&native, region);
        let plate = support_motion_in(&native_plate, region);
        assert!(landing.base_moves > 0 && plate.base_moves > 0, "{work:?}");
        assert!(landing.interface_moves > 0, "{work:?}: {landing:?}");
        assert_eq!(plate.interface_moves, 0, "{plate_work:?}: {plate:?}");
    }
    matches_reference(&native_plate, &plate_work, &plate).await;
    matches_reference(&native, &work, &landing).await;
}

#[tokio::test]
async fn organic_tree_lands_on_each_mixed_painted_lateral_belt_copy() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let work = root.join("organic-mixed-pair-landing");
    let plate_work = root.join("organic-mixed-pair-plate");
    let off_work = root.join("organic-mixed-pair-off");
    let bare = lateral_shelves(&project(
        &hybrid_shelf("0", "1"),
        &[("support_style", "organic")],
        false,
    ));
    let landing = paint_shelf_facets(&bare, Some("8"), Some("4"));
    let plate = project(&landing, &[("support_on_build_plate_only", "1")], false);
    let off = project(&landing, &[("enable_support", "0")], false);
    let native = native_slice(&runner, &work, &landing);
    let native_plate = native_slice(&runner, &plate_work, &plate);
    let native_off = native_slice(&runner, &off_work, &off);
    for left in [true, false] {
        let region = |x| (x < 110.0) == left;
        let landing = support_motion_in(&native, region);
        let plate = support_motion_in(&native_plate, region);
        assert!(landing.base_moves > 0 && plate.base_moves > 0, "{work:?}");
        assert!(
            landing.interface_moves > 0 && plate.interface_moves > 0,
            "{work:?}"
        );
        assert_ne!(landing.interface_moves, plate.interface_moves, "{work:?}");
    }
    assert_no_support(&native_off);
    matches_reference(&native_off, &off_work, &off).await;
    matches_reference(&native, &work, &landing).await;
}

#[tokio::test]
async fn organic_plate_only_uses_mixed_paint_on_each_lateral_copy() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let bare = organic_plate_shelves();
    let painted = paint_shelf_facets(&bare, Some("8"), Some("4"));
    let landing = project(&painted, &[("support_on_build_plate_only", "0")], false);
    let off = project(&painted, &[("enable_support", "0")], false);
    let hybrid = project(&painted, &[("support_style", "tree_hybrid")], false);
    let [(work, painted, native), bare, landing, off, hybrid] = [
        ("organic-painted-plate", painted),
        ("organic-bare-plate-control", bare),
        ("organic-painted-landing-control", landing),
        ("organic-painted-off-control", off),
        ("hybrid-painted-plate-control", hybrid),
    ]
    .map(|(case, input)| {
        let work = root.join(case);
        let native = native_slice(&runner, &work, &input);
        (work, input, native)
    });
    assert_no_support(&off.2);
    for left in [true, false] {
        let region = |x| (x < 110.0) == left;
        let bare_motion = support_motion_in(&bare.2, region);
        let painted_motion = support_motion_in(&native, region);
        assert!(
            painted_motion.base_moves > 0 && painted_motion.base_moves < bare_motion.base_moves
        );
        assert!(painted_motion.interface_moves > 0);
        assert_eq!(bare_motion.interface_moves, 0);
    }
    for (work, input, native) in [bare, landing, off, hybrid] {
        matches_reference(&native, &work, &input).await;
    }
    matches_reference(&native, &work, &painted).await;
}

#[tokio::test]
async fn default_plate_only_uses_mixed_paint_on_each_lateral_copy() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("default-painted-plate");
    let painted = paint_shelf_facets(&organic_plate_shelves(), Some("8"), Some("4"));
    let input = project(&painted, &[("support_style", "default")], false);
    let native = native_slice(&runner, &work, &input);
    for left in [true, false] {
        let motion = support_motion_in(&native, |x| (x < 110.0) == left);
        assert!(
            motion.base_moves > 0 && motion.interface_moves > 0,
            "{work:?}: {motion:?}"
        );
    }
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn organic_plate_only_uses_mixed_paint_on_one_placement() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let bare = organic_plate_shelf();
    let painted = paint_shelf_facets(&bare, Some("8"), Some("4"));
    let off = project(&painted, &[("enable_support", "0")], false);
    let lateral = lateral_shelves(&painted);
    let hybrid = project(&painted, &[("support_style", "tree_hybrid")], false);
    let [(work, painted, native), bare, off, lateral, hybrid] = [
        ("organic-painted-single-plate", painted),
        ("organic-bare-single-plate-control", bare),
        ("organic-painted-single-off-control", off),
        ("organic-painted-pair-plate-control", lateral),
        ("hybrid-painted-single-plate-control", hybrid),
    ]
    .map(|(case, input)| {
        let work = root.join(case);
        let native = native_slice(&runner, &work, &input);
        (work, input, native)
    });
    assert_no_support(&off.2);
    let bare_motion = support_motion_in(&bare.2, |_| true);
    let painted_motion = support_motion_in(&native, |_| true);
    assert!(painted_motion.base_moves > 0 && painted_motion.base_moves < bare_motion.base_moves);
    assert!(painted_motion.interface_moves > 0);
    assert_eq!(bare_motion.interface_moves, 0);
    for (work, input, native) in [bare, off, lateral, hybrid] {
        matches_reference(&native, &work, &input).await;
    }
    matches_reference(&native, &work, &painted).await;
}

#[tokio::test]
async fn default_plate_only_uses_mixed_paint_on_one_placement() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("default-painted-single-plate");
    let painted = paint_shelf_facets(&organic_plate_shelf(), Some("8"), Some("4"));
    let input = project(&painted, &[("support_style", "default")], false);
    let native = native_slice(&runner, &work, &input);
    let motion = support_motion_in(&native, |_| true);
    assert!(
        motion.base_moves > 0 && motion.interface_moves > 0,
        "{work:?}: {motion:?}"
    );
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn organic_tree_can_land_on_one_unpainted_belt_placement() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let work = root.join("organic-bare-single-landing");
    let plate_work = root.join("organic-bare-single-plate-control");
    let plate = organic_plate_shelf();
    let input = project(&plate, &[("support_on_build_plate_only", "0")], false);
    let native = native_slice(&runner, &work, &input);
    let native_plate = native_slice(&runner, &plate_work, &plate);
    let landing_motion = support_motion(&native);
    let plate_motion = support_motion(&native_plate);
    assert!(
        landing_motion.base_moves > 0 && plate_motion.base_moves > 0,
        "{work:?}"
    );
    assert!(
        landing_motion.interface_moves > 0,
        "{work:?}: {landing_motion:?}"
    );
    assert_eq!(
        plate_motion.interface_moves, 0,
        "{plate_work:?}: {plate_motion:?}"
    );
    matches_reference(&native_plate, &plate_work, &plate).await;
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn organic_tree_can_land_on_one_mixed_painted_belt_placement() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let plate = paint_shelf_facets(&organic_plate_shelf(), Some("8"), Some("4"));
    let input = project(&plate, &[("support_on_build_plate_only", "0")], false);
    let off = project(&input, &[("enable_support", "0")], false);
    let lateral = lateral_shelves(&input);
    let [(work, input, native), plate, off, lateral] = [
        ("organic-painted-single-landing", input),
        ("organic-painted-single-plate-control", plate),
        ("organic-painted-single-landing-off-control", off),
        ("organic-painted-lateral-landing-control", lateral),
    ]
    .map(|(case, input)| {
        let work = root.join(case);
        let native = native_slice(&runner, &work, &input);
        (work, input, native)
    });
    assert_no_support(&off.2);
    let landing_motion = support_motion(&native);
    let plate_motion = support_motion(&plate.2);
    assert!(
        landing_motion.base_moves > 0 && plate_motion.base_moves > 0,
        "{work:?}"
    );
    assert!(
        landing_motion.interface_moves > 0 && plate_motion.interface_moves > 0,
        "{work:?}"
    );
    assert_ne!(
        landing_motion.interface_moves, plate_motion.interface_moves,
        "{work:?}"
    );
    for (work, input, native) in [plate, off, lateral] {
        matches_reference(&native, &work, &input).await;
    }
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn default_tree_can_land_on_one_mixed_painted_belt_placement() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("default-painted-single-landing");
    let plate = paint_shelf_facets(&organic_plate_shelf(), Some("8"), Some("4"));
    let input = project(
        &plate,
        &[
            ("support_style", "default"),
            ("support_on_build_plate_only", "0"),
        ],
        false,
    );
    let native = native_slice(&runner, &work, &input);
    let motion = support_motion(&native);
    assert!(
        motion.base_moves > 0 && motion.interface_moves > 0,
        "{work:?}: {motion:?}"
    );
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn default_tree_plate_only_matches_native_with_a_second_used_filament_on_lateral_copies() {
    second_used_lateral_matches_native("default-second-used-lateral", "default").await;
}

#[tokio::test]
async fn tree_strong_plate_only_matches_native_with_a_second_used_filament_on_lateral_copies() {
    second_used_lateral_matches_native("tree-strong-second-used-lateral", "tree_strong").await;
}

async fn second_used_lateral_matches_native(scenario: &str, style: &str) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join(scenario);
    let input = lateral_shelves(&project(
        &hybrid_shelf_two_slots("1", "1"),
        &[("support_style", style), ("solid_infill_filament", "2")],
        false,
    ));
    let native = native_slice(&runner, &work, &input);
    for left in [true, false] {
        let region = |x| (x < 110.0) == left;
        let motion = support_motion_in(&native, region);
        assert!(motion.base_moves > 0, "{work:?}: {motion:?}");
    }
    matches_reference(&native, &work, &input).await;
}

fn organic_plate_shelves() -> Vec<u8> {
    lateral_shelves(&organic_plate_shelf())
}

fn organic_plate_shelf() -> Vec<u8> {
    project(
        &hybrid_shelf("1", "1"),
        &[("support_style", "organic")],
        false,
    )
}
