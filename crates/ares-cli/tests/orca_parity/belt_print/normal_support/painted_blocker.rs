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

#[test]
fn prints_unpainted_default_tree_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let work = runner
        .work_dir()
        .join("belt-default-tree-unpainted-control");
    let native = native_slice(&runner, &work, &default_tree_project());
    assert!(!extract_extrusions(&native).base.is_empty());
    matches_reference(&native, &work);
}

#[test]
fn painted_blocker_reduces_default_tree_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let project = default_tree_project();
    let control_work = runner.work_dir().join("belt-default-tree-native-control");
    let control = native_slice(&runner, &control_work, &project);
    let control_support = extract_extrusions(&control).base.len();

    let work = runner.work_dir().join("belt-default-tree-painted-blocker");
    let painted = native_slice(&runner, &work, &paint_underside(&project));
    let painted_support = extract_extrusions(&painted).base.len();
    assert!(
        painted_support > 0 && painted_support < control_support,
        "expected fewer Native tree support moves with a blocker, got {painted_support} vs {control_support} at {work:?}"
    );
    matches_reference(&painted, &work);
}

fn default_tree_project() -> Vec<u8> {
    single_placement(&[
        ("support_type", "tree(auto)"),
        ("support_style", "default"),
        ("support_on_build_plate_only", "1"),
    ])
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
