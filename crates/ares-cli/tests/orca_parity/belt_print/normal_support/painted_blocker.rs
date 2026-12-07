use super::{
    brim::single_placement, extract_extrusions, matches_reference, native_slice, reference,
};

#[path = "painted_blocker/grid_brim.rs"]
mod grid_brim;
#[path = "painted_blocker/manual_snug.rs"]
mod manual_snug;
#[path = "painted_blocker/organic_enforcer.rs"]
mod organic_enforcer;
#[path = "painted_blocker/tree_slim.rs"]
mod tree_slim;
#[path = "painted_blocker/tree_styles.rs"]
mod tree_styles;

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
fn prints_unpainted_snug_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-snug-unpainted-control");
    let native = native_slice(
        &runner,
        &work,
        &single_placement(&[("support_style", "snug")]),
    );
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    matches_reference(&native, &work);
}

#[test]
fn painted_blockers_reduce_snug_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let project = single_placement(&[("support_style", "snug")]);
    let control_work = runner.work_dir().join("belt-snug-native-control");
    let control = native_slice(&runner, &control_work, &project);
    let control_support = extract_extrusions(&control);

    let work = runner.work_dir().join("belt-snug-painted-blockers");
    let painted = native_slice(&runner, &work, &paint_underside(&project));
    let support = extract_extrusions(&painted);
    assert!(
        !support.base.is_empty() && support.base.len() < control_support.base.len(),
        "the painted blockers should reduce Native Snug support at {work:?}"
    );
    assert!(
        !support.interface.is_empty() && support.interface.len() < control_support.interface.len(),
        "the painted blockers should reduce Native Snug support interface at {work:?}"
    );
    matches_reference(&painted, &work);
}

#[test]
fn prints_automatic_snug_with_painted_enforcer_only_on_belt() {
    let Some(runner) = reference() else { return };
    let project = single_placement(&[("support_style", "snug")]);
    let control_work = runner.work_dir().join("belt-snug-enforcer-unpainted");
    let control = native_slice(&runner, &control_work, &project);
    let work = runner.work_dir().join("belt-snug-painted-enforcer");
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Enforcer));
    let before = extract_extrusions(&control);
    let after = extract_extrusions(&native);
    for (role, before, after) in [
        ("support", &before.base, &after.base),
        ("interface", &before.interface, &after.interface),
    ] {
        assert!(!before.is_empty() && !after.is_empty());
        assert!(
            before
                .iter()
                .map(|(_, motion)| motion)
                .ne(after.iter().map(|(_, motion)| motion)),
            "the painted enforcer should change Native Snug {role} extrusion at {work:?}"
        );
    }
    matches_reference(&native, &work);
}

#[test]
fn prints_manual_snug_with_painted_enforcer_only_on_belt() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-manual-snug-painted-enforcer");
    let native = native_slice(&runner, &work, &manual_snug_project(SnugPaint::Enforcer));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    matches_reference(&native, &work);
}

fn manual_snug_project(paint: SnugPaint) -> Vec<u8> {
    let project = single_placement(&[
        ("support_type", "normal(manual)"),
        ("support_style", "snug"),
    ]);
    paint_snug(&project, paint)
}

#[test]
fn prints_automatic_snug_with_one_painted_blocker_on_belt() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-snug-one-painted-blocker");
    let project = single_placement(&[("support_style", "snug")]);
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Blocker));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    matches_reference(&native, &work);
}

#[test]
fn prints_automatic_snug_with_painted_enforcer_and_blocker_on_belt() {
    let Some(runner) = reference() else { return };
    let project = single_placement(&[("support_style", "snug")]);
    let work = runner.work_dir().join("belt-snug-mixed-paint");
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Mixed));
    let both = extract_extrusions(&native);
    for (name, paint) in [
        ("belt-snug-mixed-blocker-control", SnugPaint::Blocker),
        ("belt-snug-mixed-enforcer-control", SnugPaint::Enforcer),
    ] {
        let control_work = runner.work_dir().join(name);
        let control = native_slice(&runner, &control_work, &paint_snug(&project, paint));
        let before = extract_extrusions(&control);
        for (role, before, after) in [
            ("support", &before.base, &both.base),
            ("interface", &before.interface, &both.interface),
        ] {
            assert!(!before.is_empty() && !after.is_empty());
            assert!(
                before
                    .iter()
                    .map(|(_, motion)| motion)
                    .ne(after.iter().map(|(_, motion)| motion)),
                "mixed paint should change Native Snug {role} extrusion relative to {control_work:?}"
            );
        }
    }
    matches_reference(&native, &work);
}

#[derive(Clone, Copy)]
enum SnugPaint {
    Blocker,
    Enforcer,
    Mixed,
}

fn paint_snug(project: &[u8], paint: SnugPaint) -> Vec<u8> {
    let faces = [
        (
            r#"v1="4" v2="5" v3="11""#,
            "4",
            !matches!(paint, SnugPaint::Blocker),
        ),
        (
            r#"v1="4" v2="11" v3="10""#,
            "8",
            !matches!(paint, SnugPaint::Enforcer),
        ),
    ];
    super::super::rewrite_project(project, |name, bytes| {
        if name != "3D/Objects/cube10.stl_1.model" {
            return bytes;
        }
        let mut model = String::from_utf8(bytes).unwrap();
        assert!(!model.contains("paint_supports="));
        for (face, state, _) in faces.into_iter().filter(|(_, _, painted)| *painted) {
            let triangle = format!("<triangle {face}/>");
            assert_eq!(model.matches(&triangle).count(), 1);
            model = model.replacen(
                &triangle,
                &format!(r#"<triangle {face} paint_supports="{state}"/>"#),
                1,
            );
        }
        model.into_bytes()
    })
}

#[test]
fn prints_unpainted_default_tree_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let work = runner
        .work_dir()
        .join("belt-default-tree-unpainted-control");
    let native = native_slice(&runner, &work, &tree_project("default"));
    assert!(!extract_extrusions(&native).base.is_empty());
    matches_reference(&native, &work);
}

#[test]
fn painted_blocker_reduces_default_tree_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let project = tree_project("default");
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

fn tree_project(style: &str) -> Vec<u8> {
    single_placement(&[
        ("support_type", "tree(auto)"),
        ("support_style", style),
        ("support_on_build_plate_only", "1"),
    ])
}

#[test]
fn prints_single_painted_blocker_with_grid_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-grid-single-painted-blocker");
    let native = native_slice(&runner, &work, &mixed_grid_project(false));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    matches_reference(&native, &work);
}

#[test]
fn prints_painted_enforcer_and_blocker_with_grid_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let control_work = runner.work_dir().join("belt-grid-mixed-native-control");
    let control = native_slice(&runner, &control_work, &mixed_grid_project(false));
    let work = runner.work_dir().join("belt-grid-mixed-painted-support");
    let mixed = native_slice(&runner, &work, &mixed_grid_project(true));
    let control = extract_extrusions(&control);
    let painted = extract_extrusions(&mixed);
    assert!(!control.base.is_empty() && !control.interface.is_empty());
    assert!(!painted.base.is_empty() && !painted.interface.is_empty());
    assert!(
        control
            .base
            .iter()
            .map(|(_, motion)| motion)
            .ne(painted.base.iter().map(|(_, motion)| motion)),
        "the painted enforcer should change Native Grid support extrusion at {work:?}"
    );
    matches_reference(&mixed, &work);
}

#[test]
fn prints_automatic_grid_with_painted_enforcer_only_on_belt() {
    let Some(runner) = reference() else { return };
    let project = single_placement(&[]);
    let control_work = runner.work_dir().join("belt-auto-grid-enforcer-unpainted");
    let control = native_slice(&runner, &control_work, &project);
    let painted = super::super::rewrite_project(&project, |name, bytes| {
        if name != "3D/Objects/cube10.stl_1.model" {
            return bytes;
        }
        let model = String::from_utf8(bytes).unwrap();
        let triangle = r#"<triangle v1="4" v2="5" v3="11"/>"#;
        assert!(!model.contains("paint_supports="));
        assert_eq!(model.matches(triangle).count(), 1);
        model
            .replacen(
                triangle,
                r#"<triangle v1="4" v2="5" v3="11" paint_supports="4"/>"#,
                1,
            )
            .into_bytes()
    });
    let work = runner.work_dir().join("belt-auto-grid-painted-enforcer");
    let native = native_slice(&runner, &work, &painted);
    let before = extract_extrusions(&control);
    let after = extract_extrusions(&native);
    assert!(!before.base.is_empty() && !before.interface.is_empty());
    assert!(!after.base.is_empty() && !after.interface.is_empty());
    assert!(
        before
            .base
            .iter()
            .map(|(_, motion)| motion)
            .ne(after.base.iter().map(|(_, motion)| motion)),
        "the painted enforcer should change Native Grid support extrusion at {work:?}"
    );
    matches_reference(&control, &control_work);
    matches_reference(&native, &work);
}

#[test]
fn prints_manual_grid_with_painted_enforcer_and_blocker_on_belt() {
    assert_manual_grid(ManualPaint::Mixed, "belt-manual-grid-mixed");
}

#[test]
fn prints_manual_grid_with_painted_enforcer_only_on_belt() {
    assert_manual_grid(ManualPaint::Enforcer, "belt-manual-grid-enforcer-only");
}

#[test]
fn prints_manual_grid_with_painted_blocker_only_on_belt() {
    assert_manual_grid(ManualPaint::Blocker, "belt-manual-grid-blocker-only");
}

#[derive(Clone, Copy)]
enum ManualPaint {
    Mixed,
    Enforcer,
    Blocker,
}

fn assert_manual_grid(paint: ManualPaint, case: &str) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join(case);
    let native = native_slice(&runner, &work, &manual_grid_project(paint));
    let support = extract_extrusions(&native);
    if matches!(paint, ManualPaint::Blocker) {
        assert!(support.base.is_empty() && support.interface.is_empty());
    } else {
        assert!(!support.base.is_empty() && !support.interface.is_empty());
    }
    matches_reference(&native, &work);
}

fn manual_grid_project(paint: ManualPaint) -> Vec<u8> {
    let project = mixed_grid_project(!matches!(paint, ManualPaint::Blocker));
    super::super::rewrite_project(&project, |name, bytes| match name {
        "Metadata/project_settings.config" => {
            let mut config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(config["support_type"], "normal(auto)");
            config["support_type"] = "normal(manual)".into();
            serde_json::to_vec(&config).unwrap()
        }
        "3D/Objects/cube10.stl_1.model" if matches!(paint, ManualPaint::Enforcer) => {
            let model = String::from_utf8(bytes).unwrap();
            let blocker = r#"<triangle v1="4" v2="11" v3="10" paint_supports="8"/>"#;
            assert_eq!(model.matches(blocker).count(), 1);
            model
                .replacen(blocker, r#"<triangle v1="4" v2="11" v3="10"/>"#, 1)
                .into_bytes()
        }
        _ => bytes,
    })
}

fn mixed_grid_project(with_enforcer: bool) -> Vec<u8> {
    let project = paint_underside(&single_placement(&[]));
    super::super::rewrite_project(&project, |name, bytes| {
        if name != "3D/Objects/cube10.stl_1.model" {
            return bytes;
        }
        let model = String::from_utf8(bytes).unwrap();
        let blocker = r#"<triangle v1="4" v2="5" v3="11" paint_supports="8"/>"#;
        assert_eq!(model.matches(blocker).count(), 1);
        let replacement = if with_enforcer {
            r#"<triangle v1="4" v2="5" v3="11" paint_supports="4"/>"#
        } else {
            r#"<triangle v1="4" v2="5" v3="11"/>"#
        };
        model.replacen(blocker, replacement, 1).into_bytes()
    })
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
