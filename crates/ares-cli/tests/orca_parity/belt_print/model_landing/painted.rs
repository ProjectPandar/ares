use super::{
    assert_no_support, assert_support_rejected, hybrid_shelf, hybrid_shelf_two_slots,
    landing_motion, matches_reference, native_slice, project, reference, rewrite_project,
    support_motion, support_motion_at, support_motion_in,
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
async fn hybrid_lands_on_the_belt_shelf_with_both_paint_states() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let unpainted = hybrid_shelf("0", "1");
    let primary = paint_shelf_facets(&unpainted, Some("8"), Some("4"));
    let reversed = paint_shelf_facets(&unpainted, Some("4"), Some("8"));
    let primary_work = root.join("hybrid-mixed-landing");
    let reversed_work = root.join("hybrid-mixed-reversed");
    let native = native_slice(&runner, &primary_work, &primary);
    let native_reversed = native_slice(&runner, &reversed_work, &reversed);
    let controls = [
        ("left-blocker", paint_shelf(&unpainted, "8")),
        (
            "right-enforcer",
            paint_shelf_facets(&unpainted, None, Some("4")),
        ),
        ("left-enforcer", paint_shelf(&unpainted, "4")),
        (
            "right-blocker",
            paint_shelf_facets(&unpainted, None, Some("8")),
        ),
        ("unpainted", unpainted),
        (
            "support-off",
            paint_shelf_facets(&hybrid_shelf("0", "0"), Some("8"), Some("4")),
        ),
    ]
    .map(|(case, input)| {
        let work = root.join(case);
        let gcode = native_slice(&runner, &work, &input);
        (work, input, gcode)
    });
    let plate = native_slice(
        &runner,
        &root.join("hybrid-mixed-plate"),
        &paint_shelf_facets(&hybrid_shelf("1", "1"), Some("8"), Some("4")),
    );
    assert_eq!(landing_motion(&native), (true, true), "{primary_work:?}");
    assert_eq!(
        landing_motion(&native_reversed),
        (true, true),
        "{reversed_work:?}"
    );
    assert_eq!(landing_motion(&plate), (false, true), "{root:?}");
    let [blocker_only, enforcer_only, .., support_off] = &controls;
    assert_no_support(&support_off.2);
    let mixed = support_motion(&native);
    for (work, _, gcode) in [blocker_only, enforcer_only] {
        let single = support_motion(gcode);
        assert!(
            mixed.base_moves != single.base_moves
                || mixed.interface_moves != single.interface_moves,
            "Native support motion did not change when removing one paint state: {work:?}"
        );
    }
    for (work, input, gcode) in controls {
        matches_reference(&gcode, &work, &input).await;
    }
    matches_reference(&native, &primary_work, &primary).await;
    matches_reference(&native_reversed, &reversed_work, &reversed).await;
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
async fn plate_only_hybrid_on_the_x30_belt_routes_around_a_painted_blocker() {
    matches_painted_x30_plate("hybrid-blocker-plate", "8", None).await;
}

#[tokio::test]
async fn plate_only_hybrid_on_the_x30_belt_supports_a_painted_enforcer() {
    matches_painted_x30_plate("hybrid-enforcer-plate", "4", None).await;
}

#[tokio::test]
async fn plate_only_hybrid_on_the_x30_belt_uses_both_paint_states() {
    matches_painted_x30_plate("hybrid-mixed-plate", "8", Some("4")).await;
}

async fn matches_painted_x30_plate(case: &str, left: &str, right: Option<&str>) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join(case);
    let input = paint_shelf_facets(&hybrid_shelf("1", "1"), Some(left), right);
    let native = native_slice(&runner, &work, &input);
    assert_eq!(landing_motion(&native), (false, true), "{work:?}");
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn disabled_plate_only_hybrid_does_not_print_support_with_both_paint_states() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("hybrid-mixed-plate-off");
    let input = paint_shelf_facets(&hybrid_shelf("1", "0"), Some("8"), Some("4"));
    let native = native_slice(&runner, &work, &input);
    assert_no_support(&native);
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn plate_only_hybrid_uses_mixed_paint_on_each_lateral_belt_copy() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let shelf = hybrid_shelf("1", "1");
    let bare = lateral_shelves(&shelf);
    let pair = paint_shelf_facets(&bare, Some("8"), Some("4"));
    let off = project(&pair, &[("enable_support", "0")], false);
    let single = paint_shelf_facets(&shelf, Some("8"), Some("4"));
    let [(pair_work, pair, native), bare, off, single] = [
        ("hybrid-mixed-pair-plate", pair),
        ("hybrid-bare-pair-plate", bare),
        ("hybrid-mixed-pair-off", off),
        ("hybrid-mixed-single-plate", single),
    ]
    .map(|(case, input)| {
        let work = root.join(case);
        let gcode = native_slice(&runner, &work, &input);
        (work, input, gcode)
    });
    assert_no_support(&off.2);
    assert_eq!(landing_motion(&single.2), (false, true), "{root:?}");
    for left in [true, false] {
        let includes_x = |x| (x < 110.0) == left;
        let painted = support_motion_in(&native, includes_x);
        let bare = support_motion_in(&bare.2, includes_x);
        assert!(
            painted.base_moves > 0 && bare.base_moves > 0,
            "{pair_work:?}"
        );
        assert!(
            painted.interface_moves > 0 && painted.interface_moves < bare.interface_moves,
            "Native paint must reduce interface extrusion on each copy: {bare:?} -> {painted:?} at {pair_work:?}"
        );
    }
    for (work, input, gcode) in [bare, off, single] {
        matches_reference(&gcode, &work, &input).await;
    }
    matches_reference(&native, &pair_work, &pair).await;
}

#[tokio::test]
async fn hybrid_lands_on_each_unpainted_lateral_belt_copy() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let work = root.join("hybrid-bare-pair-landing");
    let plate_work = root.join("hybrid-bare-pair-plate");
    let landing = lateral_shelves(&hybrid_shelf("0", "1"));
    let plate = lateral_shelves(&hybrid_shelf("1", "1"));
    let native = native_slice(&runner, &work, &landing);
    let native_plate = native_slice(&runner, &plate_work, &plate);
    assert_lateral_shelf_contacts(&native, &native_plate);
    matches_reference(&native_plate, &plate_work, &plate).await;
    matches_reference(&native, &work, &landing).await;
}

#[tokio::test]
async fn hybrid_lands_on_each_mixed_painted_lateral_belt_copy() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let work = root.join("hybrid-mixed-pair-landing");
    let shelf = paint_shelf_facets(&hybrid_shelf("0", "1"), Some("8"), Some("4"));
    let landing = lateral_shelves(&shelf);
    let native = native_slice(&runner, &work, &landing);
    let [plate, off, single] = [
        (
            "hybrid-mixed-pair-plate",
            project(&landing, &[("support_on_build_plate_only", "1")], false),
        ),
        (
            "hybrid-mixed-pair-off",
            project(&landing, &[("enable_support", "0")], false),
        ),
        ("hybrid-mixed-single-landing", shelf),
    ]
    .map(|(case, input)| {
        let work = root.join(case);
        let gcode = native_slice(&runner, &work, &input);
        (work, input, gcode)
    });
    assert_lateral_shelf_contacts(&native, &plate.2);
    assert_no_support(&off.2);
    assert_eq!(landing_motion(&single.2), (true, true), "{root:?}");
    for (work, input, gcode) in [plate, off, single] {
        matches_reference(&gcode, &work, &input).await;
    }
    matches_reference(&native, &work, &landing).await;
}

fn assert_lateral_shelf_contacts(landing: &str, plate: &str) {
    // Copy centers differ from the single shelf center by 45 mm on each side.
    for offset_x in [-45.0, 45.0] {
        let region = |x| (x < 110.0) == (offset_x < 0.0);
        let landing = support_motion_at(landing, region, offset_x);
        let plate = support_motion_at(plate, region, offset_x);
        assert!(landing.shelf && landing.right, "{offset_x}: {landing:?}");
        assert!(!plate.shelf && plate.right, "{offset_x}: {plate:?}");
    }
}

pub(super) fn lateral_shelves(input: &[u8]) -> Vec<u8> {
    rewrite_project(input, |name, bytes| match name {
        "3D/3dmodel.model" => {
            let xml = String::from_utf8(bytes).unwrap();
            let item = xml.lines().find(|line| line.contains("<item ")).unwrap();
            assert!(item.contains("110 146 0") && item.contains("00000002-b1ec"));
            let first = item.replace("110 146 0", "155 146 0");
            let second = item
                .replace("110 146 0", "65 146 0")
                .replace("00000002-b1ec", "00000003-b1ec");
            xml.replacen(item, &format!("{first}\n{second}"), 1)
                .into_bytes()
        }
        "Metadata/model_settings.config" => {
            let mut xml = String::from_utf8(bytes).unwrap();
            let start = xml.find("    <model_instance>").unwrap();
            let end = xml.find("</model_instance>").unwrap() + "</model_instance>".len();
            let instance = &xml[start..end];
            let second = instance
                .replace(
                    r#"key="instance_id" value="0""#,
                    r#"key="instance_id" value="1""#,
                )
                .replace(
                    r#"key="identify_id" value="14""#,
                    r#"key="identify_id" value="15""#,
                );
            xml.insert_str(end, &format!("\n{second}"));
            xml.into_bytes()
        }
        _ => bytes,
    })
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

#[tokio::test]
async fn hybrid_painted_blocker_on_the_x30_belt_with_an_idle_second_slot() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("hybrid-blocker-idle-slot");
    let input = paint_shelf(&hybrid_shelf_two_slots("0", "1"), "8");
    let native = native_slice(&runner, &work, &input);
    let motion = support_motion(&native);
    assert!(
        motion.base_moves > 0 && motion.interface_moves > 0,
        "{work:?}"
    );
    matches_reference(&native, &work, &input).await;
}

#[test]
fn hybrid_rejects_painted_x30_belt_with_a_second_used_filament() {
    let root = crate::artifacts::root_from_env().unwrap();
    let two_slots = hybrid_shelf_two_slots("0", "1");
    let second_used = project(&two_slots, &[("solid_infill_filament", "2")], false);
    assert_support_rejected(
        &root,
        "hybrid-blocker-two-used-filaments",
        &paint_shelf(&second_used, "8"),
    );
}

fn paint_shelf(input: &[u8], state: &str) -> Vec<u8> {
    paint_shelf_facets(input, Some(state), None)
}

pub(super) fn paint_shelf_facets(input: &[u8], left: Option<&str>, right: Option<&str>) -> Vec<u8> {
    rewrite_project(input, |name, bytes| {
        if name != "3D/Objects/cube10.stl_1.model" {
            return bytes;
        }
        let mut model = String::from_utf8(bytes).unwrap();
        assert!(!model.contains("paint_supports="));
        for (face, state) in [
            (r#"<triangle v1="14" v2="16" v3="19""#, left),
            (r#"<triangle v1="24" v2="12" v3="13""#, right),
        ] {
            if let Some(state) = state {
                let unpainted = format!("{face}/>");
                assert_eq!(model.matches(&unpainted).count(), 1);
                model = model.replacen(
                    &unpainted,
                    &format!(r#"{face} paint_supports="{state}"/>"#),
                    1,
                );
            }
        }
        model.into_bytes()
    })
}
