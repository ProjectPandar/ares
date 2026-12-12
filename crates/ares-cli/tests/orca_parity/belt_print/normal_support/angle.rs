use super::{Axis, extract_extrusions, fixture, matches_reference, native_slice, reference};

#[test]
fn prints_belt_support_at_a_90_degree_rotation_angle() {
    angle_support("90");
}

#[test]
fn prints_belt_support_at_a_0_degree_rotation_angle() {
    angle_support("0");
}

fn angle_support(angle: &str) {
    let Some(runner) = reference() else { return };
    let work = runner
        .work_dir()
        .join(format!("belt-support-angle-{angle}"));
    let model = fixture(Axis::X, "0", &[("belt_slice_rotation_angle", angle)]);
    let native = native_slice(&runner, &work, &model);
    let result = extract_extrusions(&native);
    assert!(
        !result.base.is_empty() && !result.interface.is_empty(),
        "expected support and interface motion at {work:?}"
    );
    matches_reference(&native, &work);
}
