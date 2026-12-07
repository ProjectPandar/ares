use super::{Axis, extract_extrusions, fixture, matches_reference, native_slice, reference};

const SETTINGS: &[(&str, &str)] = &[("brim_type", "no_brim"), ("raft_layers", "0")];

#[test]
fn painted_blocker_reduces_grid_support_on_a_y_tilted_belt() {
    let Some(runner) = reference() else { return };
    let project = fixture(Axis::Y, "0", SETTINGS);
    let control_work = runner.work_dir().join("belt-y-grid-unpainted");
    let painted_work = runner.work_dir().join("belt-y-grid-blocker");
    let control = native_slice(&runner, &control_work, &project);
    let painted = native_slice(&runner, &painted_work, &paint_blocker(&project));
    let before = extract_extrusions(&control);
    let after = extract_extrusions(&painted);
    for (role, before, after) in [
        ("support", before.base.len(), after.base.len()),
        ("interface", before.interface.len(), after.interface.len()),
    ] {
        assert!(
            after > 0 && after < before,
            "Native {role}: {before} -> {after} at {painted_work:?}"
        );
    }
    matches_reference(&control, &control_work);
    matches_reference(&painted, &painted_work);
}

#[test]
fn prints_unpainted_grid_support_on_a_y_tilted_belt() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-y-grid-unpainted");
    let native = native_slice(&runner, &work, &fixture(Axis::Y, "0", SETTINGS));
    matches_reference(&native, &work);
}

#[test]
fn prints_one_grid_blocker_on_an_x_tilted_belt() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-x-grid-blocker");
    let native = native_slice(
        &runner,
        &work,
        &paint_blocker(&fixture(Axis::X, "0", SETTINGS)),
    );
    matches_reference(&native, &work);
}

fn paint_blocker(project: &[u8]) -> Vec<u8> {
    super::super::rewrite_project(project, |name, bytes| {
        if name != "3D/Objects/cube10.stl_1.model" {
            return bytes;
        }
        let triangle = r#"<triangle v1="4" v2="5" v3="11"/>"#;
        let xml = String::from_utf8(bytes).unwrap();
        assert_eq!(xml.matches(triangle).count(), 1);
        xml.replacen(
            triangle,
            r#"<triangle v1="4" v2="5" v3="11" paint_supports="8"/>"#,
            1,
        )
        .into_bytes()
    })
}
