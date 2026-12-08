use super::{
    assert_no_support, assert_support_rejected, hybrid_shelf, matches_reference, native_slice,
    painted::{lateral_shelves, paint_shelf_facets},
    project, reference, support_motion_in,
};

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
    assert_support_rejected(root, "organic-mixed-pair-plate", &plate);
    matches_reference(&native_off, &off_work, &off).await;
    matches_reference(&native, &work, &landing).await;
}
