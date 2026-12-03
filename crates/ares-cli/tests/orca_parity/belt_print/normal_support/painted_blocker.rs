use super::{
    brim::single_placement, extract_extrusions, matches_reference, native_slice, reference,
};

#[test]
fn painted_blocker_reduces_grid_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let project = single_placement(&[]);
    let control_work = runner.work_dir().join("belt-grid-unpainted-control");
    let control = native_slice(&runner, &control_work, &project);
    let control_support = extract_extrusions(&control);

    let painted_work = runner.work_dir().join("belt-grid-painted-blocker");
    let painted = native_slice(&runner, &painted_work, &paint_underside(&project));
    let painted_support = extract_extrusions(&painted);
    assert!(
        !painted_support.base.is_empty() && painted_support.base.len() < control_support.base.len(),
        "the painted blocker should reduce Grid support at {painted_work:?}"
    );
    assert!(
        !painted_support.interface.is_empty()
            && painted_support.interface.len() < control_support.interface.len(),
        "the painted blocker should reduce support interface at {painted_work:?}"
    );
    matches_reference(&control, &control_work);
    matches_reference(&painted, &painted_work);
}

fn paint_underside(project: &[u8]) -> Vec<u8> {
    super::super::rewrite_project(project, |name, bytes| {
        if name != "3D/Objects/cube10.stl_1.model" {
            return bytes;
        }
        let mut model = String::from_utf8(bytes).unwrap();
        for underside in [r#"v1="4" v2="5" v3="11""#, r#"v1="4" v2="11" v3="10""#] {
            let triangle = format!("<triangle {underside}/>");
            assert_eq!(model.matches(&triangle).count(), 1);
            model = model.replace(
                &triangle,
                &format!(r#"<triangle {underside} paint_supports="8"/>"#),
            );
        }
        model.into_bytes()
    })
}
