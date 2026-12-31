#[path = "mesh_boolean/support.rs"]
mod support;

use ares_core::{
    MESH_BOOLEAN_WARNING, MeshBooleanOperation, MeshBooleanOutcome, PlaterSession,
    ProjectVolumeType,
};
use support::*;

#[test]
fn three_operations_replace_source_and_choose_tool_deletion() {
    let cases = [
        (
            MeshBooleanOperation::Union,
            false,
            1usize,
            [0.0, 0.0, 0.0],
            [122.5, 120.0, 5.0],
            4300.0,
            [450.0, 450.0, 400.0],
            "base-box.stl - union",
        ),
        (
            MeshBooleanOperation::Difference,
            false,
            2,
            [10.0, 10.0, 5.0],
            [110.0, 110.0, 0.0],
            3700.0,
            [350.0, 350.0, 400.0],
            "base-box.stl - difference",
        ),
        (
            MeshBooleanOperation::Difference,
            true,
            1,
            [0.0, 0.0, 0.0],
            [120.0, 120.0, 5.0],
            3700.0,
            [350.0, 350.0, 400.0],
            "base-box.stl - difference",
        ),
        (
            MeshBooleanOperation::Intersection,
            false,
            2,
            [17.5, 10.0, 3.0],
            [110.0, 110.0, 0.0],
            300.0,
            [50.0, 50.0, 50.0],
            "base-box.stl - intersection",
        ),
        (
            MeshBooleanOperation::Intersection,
            true,
            1,
            [0.0, 0.0, 0.0],
            [127.5, 120.0, 3.0],
            300.0,
            [50.0, 50.0, 50.0],
            "base-box.stl - intersection",
        ),
    ];
    for (
        operation,
        delete_input,
        count,
        offset,
        instance,
        expected_volume,
        expected_sections,
        name,
    ) in cases
    {
        let mut session = PlaterSession::load(crossing()).unwrap();
        session
            .set_volume_option(0, 0, "wall_loops", Some("5"))
            .unwrap();
        let old_id = session.project().objects()[0].volumes()[0].id();
        let outcome = session
            .mesh_boolean(request(operation, delete_input, false))
            .unwrap();
        let MeshBooleanOutcome::Applied {
            new_volume,
            new_volume_id,
            ..
        } = outcome
        else {
            panic!("{operation:?} failed: {outcome:?}");
        };
        let object = &session.project().objects()[0];
        assert_eq!(
            object.volumes().len(),
            count,
            "{operation:?} {delete_input}"
        );
        assert_eq!(new_volume, 0);
        assert_ne!(new_volume_id, old_id);
        let part = &object.volumes()[new_volume];
        assert_eq!(part.id(), new_volume_id);
        assert_eq!(part.name(), name);
        assert_eq!(part.volume_type(), ProjectVolumeType::ModelPart);
        if count == 1 {
            assert_eq!(
                session
                    .project()
                    .object_config(0)
                    .get("wall_loops")
                    .map(String::as_str),
                Some("5")
            );
        } else {
            assert_eq!(
                session
                    .project()
                    .volume_options(0, new_volume)
                    .get("wall_loops")
                    .map(String::as_str),
                Some("5")
            );
        }
        assert!(
            nearest(translation(part.transform()), offset),
            "{operation:?}: {:?}",
            translation(part.transform())
        );
        assert!(nearest(
            translation(object.instances()[0].transform()),
            instance
        ));
        assert!(linear_is_identity(part.transform()));
        let volume = volume_of(&session, new_volume);
        assert!(
            (volume - expected_volume).abs() < 0.05,
            "{operation:?}: {volume}"
        );
        let sections = sections_of(&session, new_volume);
        assert!(
            sections
                .iter()
                .zip(expected_sections)
                .all(|(a, e)| (a - e).abs() < 0.05),
            "{operation:?}: {sections:?}"
        );
    }
}

#[test]
fn negative_tool_and_negative_source_keep_type_and_sort_order() {
    let mut session = PlaterSession::load(negative_tool(&crossing())).unwrap();
    let outcome = session
        .mesh_boolean(request(MeshBooleanOperation::Difference, false, false))
        .unwrap();
    let MeshBooleanOutcome::Applied { new_volume, .. } = outcome else {
        panic!("{outcome:?}");
    };
    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 2);
    assert_eq!(new_volume, 0);
    assert_eq!(
        object.volumes()[0].volume_type(),
        ProjectVolumeType::ModelPart
    );
    assert_eq!(
        object.volumes()[1].volume_type(),
        ProjectVolumeType::NegativeVolume
    );
    assert_eq!(object.volumes()[1].name(), "overlay-box.stl");

    let mut session = PlaterSession::load(negative_tool(&crossing())).unwrap();
    let outcome = session
        .mesh_boolean(request(MeshBooleanOperation::Union, false, false))
        .unwrap();
    assert!(matches!(
        outcome,
        MeshBooleanOutcome::Applied { new_volume: 0, .. }
    ));
    assert_eq!(session.project().objects()[0].volumes().len(), 1);
    assert_eq!(
        session.project().objects()[0].volumes()[0].volume_type(),
        ProjectVolumeType::ModelPart
    );

    let mut session = PlaterSession::load(negative_source(&crossing())).unwrap();
    let outcome = session
        .mesh_boolean(request(MeshBooleanOperation::Difference, false, false))
        .unwrap();
    let MeshBooleanOutcome::Applied { new_volume, .. } = outcome else {
        panic!("{outcome:?}");
    };
    let object = &session.project().objects()[0];
    assert_eq!(new_volume, 1);
    assert_eq!(
        object.volumes()[0].volume_type(),
        ProjectVolumeType::ModelPart
    );
    assert_eq!(
        object.volumes()[1].volume_type(),
        ProjectVolumeType::NegativeVolume
    );
    assert_eq!(object.volumes()[1].name(), "base-box.stl - difference");
}

#[test]
fn source_transform_is_baked_and_new_part_is_only_centered() {
    for (operation, expected_volume, offset, instance) in [
        (
            MeshBooleanOperation::Union,
            2300.0,
            [0.0, 0.0, 0.0],
            [127.5, 120.0, 5.0],
        ),
        (
            MeshBooleanOperation::Difference,
            1700.0,
            [15.0, 10.0, 5.0],
            [110.0, 110.0, 0.0],
        ),
        (
            MeshBooleanOperation::Intersection,
            300.0,
            [17.5, 10.0, 3.0],
            [110.0, 110.0, 0.0],
        ),
    ] {
        let mut session = PlaterSession::load(transformed_source()).unwrap();
        let outcome = session
            .mesh_boolean(request(operation, false, false))
            .unwrap();
        let MeshBooleanOutcome::Applied { new_volume, .. } = outcome else {
            panic!("{operation:?}: {outcome:?}");
        };
        let object = &session.project().objects()[0];
        let part = &object.volumes()[new_volume];
        let volume = volume_of(&session, new_volume);
        assert!(
            (volume - expected_volume).abs() < 0.05,
            "{operation:?}: {volume}"
        );
        assert!(linear_is_identity(part.transform()));
        assert!(nearest(translation(part.transform()), offset));
        assert!(nearest(
            translation(object.instances()[0].transform()),
            instance
        ));
    }
}

#[test]
fn sinking_and_auto_drop_follow_the_bed_rule() {
    let mut session =
        PlaterSession::load(with_item(&crossing(), "1 0 0 0 1 0 0 0 1 110 110 -5", true)).unwrap();
    session
        .mesh_boolean(request(MeshBooleanOperation::Difference, true, false))
        .unwrap();
    let object = &session.project().objects()[0];
    assert!(nearest(
        translation(object.instances()[0].transform()),
        [120.0, 120.0, 0.0]
    ));

    let mut session = PlaterSession::load(tool_below()).unwrap();
    let outcome = session
        .mesh_boolean(request(MeshBooleanOperation::Difference, true, false))
        .unwrap();
    assert!(matches!(
        outcome,
        MeshBooleanOutcome::Applied { new_volume: 0, .. }
    ));
    let object = &session.project().objects()[0];
    let volume = volume_of(&session, 0);
    assert!((volume - 2800.0).abs() < 0.05, "{volume}");
    assert!(nearest(
        translation(object.instances()[0].transform()),
        [120.0, 120.0, 3.5]
    ));

    let mut session =
        PlaterSession::load(with_item(&crossing(), "1 0 0 0 1 0 0 0 1 110 110 5", false)).unwrap();
    let outcome = session
        .mesh_boolean(request(MeshBooleanOperation::Difference, false, false))
        .unwrap();
    assert!(matches!(outcome, MeshBooleanOutcome::Applied { .. }));
    assert!(nearest(
        translation(session.project().objects()[0].instances()[0].transform()),
        [110.0, 110.0, 5.0]
    ));
}

#[test]
fn painting_keep_flag_and_operation_rules_compare_areas() {
    for (operation, expected) in [
        (MeshBooleanOperation::Union, 400.0),
        (MeshBooleanOperation::Difference, 340.0),
        (MeshBooleanOperation::Intersection, 120.0),
    ] {
        for keep in [false, true] {
            let mut session = PlaterSession::load(crossing()).unwrap();
            let object_id = session.project().objects()[0].id();
            let outcome = session
                .mesh_boolean(request(operation, true, keep))
                .unwrap();
            let MeshBooleanOutcome::Applied { new_volume_id, .. } = outcome else {
                panic!("{operation:?}: {outcome:?}");
            };
            let area = painted_area(&session, object_id, new_volume_id);
            if keep {
                assert!(
                    (area - expected).abs() <= expected * 0.01,
                    "{operation:?}: {area} vs {expected}"
                );
            } else {
                assert_eq!(area, 0.0, "{operation:?}");
            }
        }
    }
}

// ARD-0142: User-approved divergence: an open input mesh (2027-01-01): every operation refuses an open mesh.
#[test]
fn failures_warn_do_not_change_the_model_or_take_an_undo_step() {
    for (bytes, operation) in [
        (open_mesh(), MeshBooleanOperation::Union),
        (open_mesh(), MeshBooleanOperation::Difference),
        (open_mesh(), MeshBooleanOperation::Intersection),
        (disjoint(), MeshBooleanOperation::Intersection),
    ] {
        let mut session = PlaterSession::load(bytes).unwrap();
        let before = saved(&session);
        let snapshot = session.snapshot();
        let outcome = session
            .mesh_boolean(request(operation, true, false))
            .unwrap();
        assert_eq!(
            outcome,
            MeshBooleanOutcome::Failed {
                warning: MESH_BOOLEAN_WARNING
            }
        );
        assert_eq!(saved(&session), before);
        session.load_snapshot(&snapshot);
        assert_eq!(saved(&session), before);
    }
}

#[test]
fn containment_stays_exact_and_undo_redo_restore_the_model() {
    for (operation, expected) in [
        (MeshBooleanOperation::Union, 4000.0),
        (MeshBooleanOperation::Difference, 3400.0),
        (MeshBooleanOperation::Intersection, 600.0),
    ] {
        let mut session = PlaterSession::load(PAINTED.to_vec()).unwrap();
        let before = saved(&session);
        let before_snapshot = session.snapshot();
        let outcome = session
            .mesh_boolean(request(operation, true, false))
            .unwrap();
        let MeshBooleanOutcome::Applied { new_volume: 0, .. } = outcome else {
            panic!("{operation:?}: {outcome:?}");
        };
        let volume = volume_of(&session, 0);
        assert!((volume - expected).abs() < 0.05, "{operation:?}: {volume}");
        let after = saved(&session);
        let after_snapshot = session.snapshot();
        session.load_snapshot(&before_snapshot);
        assert_eq!(saved(&session), before);
        session.load_snapshot(&after_snapshot);
        assert_eq!(saved(&session), after);
    }
}

#[test]
fn invalid_selection_and_identical_parts_are_refused() {
    let mut session = PlaterSession::load(crossing()).unwrap();
    let mut req = request(MeshBooleanOperation::Union, false, false);
    req.tool = req.source;
    assert!(session.mesh_boolean(req).is_err());
    req.tool = 9;
    assert!(session.mesh_boolean(req).is_err());
    req = request(MeshBooleanOperation::Union, false, false);
    req.object = 9;
    assert!(session.mesh_boolean(req).is_err());
    let multi = include_bytes!(
        "../../../tests/parity/saved-multipart-affine-instances/rotated-duplicate.3mf"
    );
    let mut session = PlaterSession::load(multi.to_vec()).unwrap();
    assert!(session.project().objects()[0].instances().len() > 1);
    assert!(
        session
            .mesh_boolean(request(MeshBooleanOperation::Union, false, false))
            .is_ok()
    );
}
