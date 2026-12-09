use super::{
    hybrid_shelf, matches_reference, native_slice, painted::paint_shelf_facets, project, reference,
    support_motion,
};

#[tokio::test]
async fn bare_hybrid_rests_on_the_model_at_x45() {
    compare_model_rest("45", false).await;
}

#[tokio::test]
async fn bare_hybrid_rests_on_the_model_at_x35() {
    compare_model_rest("35", false).await;
}

#[tokio::test]
async fn mixed_painted_hybrid_rests_on_the_model_at_x45() {
    compare_model_rest("45", true).await;
}

#[tokio::test]
async fn mixed_painted_hybrid_rests_on_the_model_at_x35() {
    compare_model_rest("35", true).await;
}

#[tokio::test]
async fn plate_only_hybrid_uses_mixed_paint_at_x45() {
    compare_mixed_plate_only("45").await;
}

#[tokio::test]
async fn plate_only_hybrid_uses_mixed_paint_at_x35() {
    compare_mixed_plate_only("35").await;
}

async fn compare_model_rest(angle: &str, mixed: bool) {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let (plate, paint) = if mixed {
        (mixed_paint(&plate_shelf(angle)), "mixed")
    } else {
        (plate_shelf(angle), "bare")
    };
    let work = root.join(format!("x{angle}-hybrid-{paint}-model"));
    let plate_work = root.join(if mixed {
        format!("x{angle}-hybrid-mixed-plate-control")
    } else {
        format!("x{angle}-hybrid-bare-plate")
    });
    let input = project(&plate, &[("support_on_build_plate_only", "0")], false);
    let native = native_slice(&runner, &work, &input);
    let native_plate = native_slice(&runner, &plate_work, &plate);
    let (model, plate_only) = (support_motion(&native), support_motion(&native_plate));
    assert!(
        model.base_moves > 0 && plate_only.base_moves > 0,
        "{root:?}"
    );
    assert!(model.interface_moves > 0, "{work:?}: {model:?}");
    assert_ne!(
        model.interface_moves, plate_only.interface_moves,
        "model rest must change Native interface extrusion at {root:?}"
    );
    if !mixed {
        matches_reference(&native_plate, &plate_work, &plate).await;
    }
    matches_reference(&native, &work, &input).await;
}

async fn compare_mixed_plate_only(angle: &str) {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let work = root.join(format!("x{angle}-hybrid-mixed-plate"));
    let bare_work = root.join(format!("x{angle}-hybrid-bare-plate-control"));
    let bare = plate_shelf(angle);
    let input = mixed_paint(&bare);
    let native = native_slice(&runner, &work, &input);
    let native_bare = native_slice(&runner, &bare_work, &bare);
    let (painted, unpainted) = (support_motion(&native), support_motion(&native_bare));
    assert!(
        painted.base_moves > 0 && painted.interface_moves > 0,
        "{work:?}"
    );
    assert_ne!(
        painted.interface_moves, unpainted.interface_moves,
        "mixed paint must change Native interface extrusion at {root:?}"
    );
    matches_reference(&native, &work, &input).await;
}

fn plate_shelf(angle: &str) -> Vec<u8> {
    project(
        &hybrid_shelf("1", "1"),
        &[("belt_slice_rotation_angle", angle)],
        false,
    )
}

fn mixed_paint(input: &[u8]) -> Vec<u8> {
    paint_shelf_facets(input, Some("8"), Some("4"))
}
