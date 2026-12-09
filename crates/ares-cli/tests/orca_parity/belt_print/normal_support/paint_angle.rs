use super::super::{
    organic_support::{matches_reference, native_slice, project, reference},
    rewrite_project,
};
use super::extract_extrusions;

const SHELF: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-tree-support/slim-shelf.3mf");

#[tokio::test]
async fn grid_blocker_reduces_support_at_x35() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let cases = ["45", "35"].map(|angle| {
        let bare = grid_shelf(angle);
        let painted = paint_blocker(&bare);
        let bare_work = root.join(format!("x{angle}-grid-bare-plate"));
        let painted_work = root.join(format!("x{angle}-grid-blocker-plate"));
        let native_bare = native_slice(&runner, &bare_work, &bare);
        let native_painted = native_slice(&runner, &painted_work, &painted);
        let before = extract_extrusions(&native_bare);
        let after = extract_extrusions(&native_painted);
        assert!(
            !before.base.is_empty() && !after.base.is_empty(),
            "{root:?}"
        );
        assert!(
            !after.interface.is_empty() && after.interface.len() < before.interface.len(),
            "painted blocker must reduce Native Grid interface extrusion at {painted_work:?}"
        );
        [
            (bare_work, bare, native_bare),
            (painted_work, painted, native_painted),
        ]
    });
    for (work, input, native) in cases.into_iter().flatten() {
        matches_reference(&native, &work, &input).await;
    }
}

fn grid_shelf(angle: &str) -> Vec<u8> {
    project(
        SHELF,
        &[
            ("belt_slice_rotation_angle", angle),
            ("enable_support", "1"),
            ("support_type", "normal(auto)"),
            ("support_style", "grid"),
            ("support_on_build_plate_only", "1"),
        ],
        false,
    )
}

fn paint_blocker(input: &[u8]) -> Vec<u8> {
    rewrite_project(input, |name, bytes| {
        if name != "3D/Objects/cube10.stl_1.model" {
            return bytes;
        }
        let model = String::from_utf8(bytes).unwrap();
        let triangle = r#"<triangle v1="14" v2="16" v3="19"/>"#;
        assert!(!model.contains("paint_supports="));
        assert_eq!(model.matches(triangle).count(), 1);
        model
            .replacen(
                triangle,
                r#"<triangle v1="14" v2="16" v3="19" paint_supports="8"/>"#,
                1,
            )
            .into_bytes()
    })
}
