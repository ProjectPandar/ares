//! Planar cut on multi-volume and multi-instance objects
//! (`docs/architecture/2026-12-22-plater-cut-multi-volume.md`):
//! `Cut::perform_with_plane` (`CutUtils.cpp:316-367`). Native slices the saved
//! post-cut project; Ares slices the session edits from the original.

use ares_core::{ConfigOverrides, PlaterSession, ProjectVolumeType, SliceError};

use super::super::plater_archive::rewrite_archive;
use super::assert_oracle_like_native;
use crate::runner::repo_root;

const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
const MULTIVOLUME: &str = "tests/parity/planar-cut/clone-multivolume.3mf";

fn read(path: &str) -> Vec<u8> {
    std::fs::read(repo_root().join(path)).unwrap()
}

fn translation(session: &PlaterSession, object: usize, instance: usize) -> [f64; 3] {
    let matrix = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

#[test]
fn plater_cut_multi_instance_like_native() {
    let mut session = PlaterSession::load(read(PRISM)).unwrap();
    session.increase_instances(0, 1).unwrap();
    assert_eq!(session.plates()[0].instances, vec![(0, 0), (0, 1)]);
    let source_0 = translation(&session, 0, 0);
    let source_1 = translation(&session, 0, 1);
    session.cut((0, 0), 5.0, [true, true]).unwrap();

    let objects = session.project().objects();
    assert_eq!(objects.len(), 2);
    for object in objects {
        assert_eq!(object.instances().len(), 2);
    }
    assert_eq!(translation(&session, 0, 0), [source_0[0], source_0[1], 1.0]);
    assert_eq!(translation(&session, 0, 1), [source_1[0], source_1[1], 1.0]);
    assert_eq!(translation(&session, 1, 0), source_0);
    assert_eq!(translation(&session, 1, 1), source_1);
    assert_eq!(
        session.plates()[0].instances,
        vec![(0, 0), (0, 1), (1, 0), (1, 1)]
    );
    // Native CLI refuses overlapping toolpaths; separate the two result
    // objects on the plate before asking Native to slice the oracle.
    for instance in 0..2 {
        session
            .translate_instance(1, instance, [-80.0, 0.0, 0.0])
            .unwrap();
    }
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-multi-instance", &session, oracle, 1);
}

#[test]
fn plater_cut_multivolume_modifier_like_native() {
    let mut session = PlaterSession::load(read(MULTIVOLUME)).unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
    session.cut((0, 0), 5.0, [true, true]).unwrap();

    let objects = session.project().objects();
    assert_eq!(objects.len(), 2);
    for object in objects {
        assert_eq!(object.instances().len(), 1);
        assert_eq!(object.volumes().len(), 2);
        assert_eq!(
            object.volumes()[0].volume_type(),
            ProjectVolumeType::ModelPart
        );
        assert_eq!(
            object.volumes()[1].volume_type(),
            ProjectVolumeType::NegativeVolume
        );
    }
    assert_eq!(translation(&session, 0, 0), [80.0, 50.0, 1.0]);
    assert_eq!(translation(&session, 1, 0), [80.0, 50.0, 6.0]);
    session.translate_instance(1, 0, [80.0, 0.0, 0.0]).unwrap();
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-multivolume-modifier", &session, oracle, 1);
}

fn multivolume_with_modifier_at_x100() -> Vec<u8> {
    let input = read(MULTIVOLUME);
    rewrite_archive(&input, |name, text| {
        (name == "3D/3dmodel.model").then(|| {
            let from = "transform=\"1 0 0 0 1 0 0 0 1 10 0 0\"";
            let to = "transform=\"1 0 0 0 1 0 0 0 1 100 0 0\"";
            assert!(
                text.contains(from),
                "3dmodel has no x=10 modifier component"
            );
            text.replacen(from, to, 1)
        })
    })
}

fn painted_prism() -> Vec<u8> {
    let input = read(PRISM);
    rewrite_archive(&input, |name, text| {
        (name == "3D/Objects/cut-prism.stl_1.model").then(|| {
            let from = "<triangle v1=\"0\" v2=\"1\" v3=\"2\"/>";
            let to = "<triangle v1=\"0\" v2=\"1\" v3=\"2\" paint_seam=\"4\"/>";
            assert!(text.contains(from), "prism mesh has no first triangle");
            text.replacen(from, to, 1)
        })
    })
}

#[test]
fn plater_cut_multivolume_drops_nonintersecting_modifier_like_native() {
    let mut session = PlaterSession::load(multivolume_with_modifier_at_x100()).unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
    session.cut((0, 0), 5.0, [true, true]).unwrap();

    let objects = session.project().objects();
    assert_eq!(objects.len(), 2);
    for object in objects {
        assert_eq!(object.volumes().len(), 1);
        assert_eq!(
            object.volumes()[0].volume_type(),
            ProjectVolumeType::ModelPart
        );
    }
    session.translate_instance(1, 0, [80.0, 0.0, 0.0]).unwrap();
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-multivolume-dropped-modifier", &session, oracle, 1);
}

#[test]
fn plater_cut_multi_instance_painted_refused() {
    let mut session = PlaterSession::load(painted_prism()).unwrap();
    session.increase_instances(0, 1).unwrap();
    let error = session.cut((0, 0), 5.0, [true, true]).unwrap_err();
    let message = error.to_string();
    assert!(matches!(error, SliceError::InvalidInput(_)), "{error:?}");
    assert!(message.contains("painting"), "{message}");
    assert!(message.contains("CutUtils.cpp:293-305"), "{message}");
    assert!(message.contains("Model.cpp:2179-2205"), "{message}");
}

#[test]
fn plater_cut_multivolume_parts_like_native() {
    let mut session = PlaterSession::load(read(MULTIVOLUME)).unwrap();
    session.cut_to_parts((0, 0), 5.0).unwrap();

    let objects = session.project().objects();
    assert_eq!(objects.len(), 1);
    let object = &objects[0];
    assert_eq!(object.instances().len(), 1);
    assert_eq!(object.volumes().len(), 3);
    assert_eq!(
        object
            .volumes()
            .iter()
            .map(|volume| volume.volume_type())
            .collect::<Vec<_>>(),
        vec![
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::NegativeVolume,
        ]
    );
    assert!(object.volumes()[0].name().ends_with("_A"));
    assert!(object.volumes()[1].name().ends_with("_B"));
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-multivolume-parts", &session, oracle, 1);
}

/// `tests/parity/planar-cut/split-nonmodel-modifier.3mf` or its saved cut, with settings written into
/// each object, solid and modifier.
fn configured(input: &[u8]) -> Vec<u8> {
    let settings = [
        (
            "<object ",
            r#"<metadata key="wall_loops" value="4"/><metadata key="sparse_infill_density" value="30%"/>"#,
        ),
        (
            r#"subtype="normal_part""#,
            r#"<metadata key="top_shell_layers" value="7"/>"#,
        ),
        (
            r#"subtype="modifier_part""#,
            r#"<metadata key="sparse_infill_density" value="60%"/>"#,
        ),
    ];
    rewrite_archive(input, |name, text| {
        (name == "Metadata/model_settings.config").then(|| {
            text.lines()
                .map(|line| {
                    let own = settings.iter().find(|(element, _)| line.contains(element));
                    format!("{line}\n{}", own.map_or("", |(_, metadata)| metadata))
                })
                .collect()
        })
    })
}

/// The live session and its saved file, against the cut of the plain project with the settings
/// written into it by hand.
#[test]
fn plater_cut_keeps_the_settings_like_native() {
    let input = read("tests/parity/planar-cut/split-nonmodel-modifier.3mf");
    let cut = |input| {
        let mut session = PlaterSession::load(input).unwrap();
        session.cut((0, 0), 5.0, [true, true]).unwrap();
        session.translate_instance(1, 0, [0.0, 60.0, 0.0]).unwrap();
        session
    };
    let save = |session: &PlaterSession| session.save_project(&ConfigOverrides::default()).unwrap();
    let session = cut(configured(&input));
    let oracle = configured(&save(&cut(input)));
    assert_oracle_like_native("cut-settings", &session, oracle.clone(), 1);
    let reloaded = PlaterSession::load(save(&session)).unwrap();
    assert_oracle_like_native("cut-settings", &reloaded, oracle, 1);
}
