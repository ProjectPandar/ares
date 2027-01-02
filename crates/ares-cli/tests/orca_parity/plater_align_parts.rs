//! Parts-mode align and distribute (`docs/architecture/2026-12-22-plater-align-parts.md`):
//! `GLGizmoAlignment` parts branches. Native slices the saved post-edit project; Ares
//! slices the session edits from the original.

use ares_core::CoordinateType;
use ares_core::plater::{
    AlignParent, AlignType, DistributeType, PartsAlign, PartsDistribute, PartsSelectionMode,
};
use ares_core::{
    ConfigOverrides, CutPlug, CutPlugShape, CutPlugStyle, PlaterSession, ProjectVolumeType,
    SliceError,
};

use super::{assert_oracle_like_native, rewrite_archive};
use crate::runner::repo_root;

const DISCONNECTED: &str = "tests/parity/planar-cut/split-disconnected.3mf";
const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
const MULTIVOLUME: &str = "tests/parity/planar-cut/clone-multivolume.3mf";

fn read(path: &str) -> Vec<u8> {
    std::fs::read(repo_root().join(path)).unwrap()
}

fn attribute<'a>(element: &'a str, name: &str) -> &'a str {
    let start = element.find(&format!("{name}=\"")).unwrap() + name.len() + 2;
    &element[start..start + element[start..].find('"').unwrap()]
}

/// `split-disconnected.3mf` with the three disconnected prisms offset so their combined
/// bounding-box center is `(25, 20, 4)`. The loader moves that center into the instance and
/// centers the mesh, so `split_to_parts` stores the prism centers relative to it:
/// `(-25,-20,-4)`, `(-10,0,4)` and `(25,20,0)`. With the instance at `(160.5, 156, 10)`
/// their world centers are `(135.5,136,6)`, `(150.5,156,14)` and `(185.5,176,10)`.
pub(super) fn parts_input() -> Vec<u8> {
    let offsets = [[0.0, 0.0, 0.0], [-5.0, 20.0, 8.0], [10.0, 40.0, 4.0]];
    let input = read(DISCONNECTED);
    rewrite_archive(&input, |name, text| {
        if name != "3D/Objects/cut-prism.stl_1.model" {
            return None;
        }
        let mut vertex = 0usize;
        let mut edited = String::new();
        for line in text.split_inclusive('\n') {
            if !line.trim_start().starts_with("<vertex ") {
                edited.push_str(line);
                continue;
            }
            let offset = offsets[vertex / 8];
            vertex += 1;
            let x = attribute(line, "x").parse::<f64>().unwrap() + offset[0];
            let y = attribute(line, "y").parse::<f64>().unwrap() + offset[1];
            let z = attribute(line, "z").parse::<f64>().unwrap() + offset[2];
            let indent = &line[..line.find("<vertex ").unwrap()];
            edited.push_str(&format!("{indent}<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\" />"));
            if line.ends_with('\n') {
                edited.push('\n');
            }
        }
        assert_eq!(vertex, 24, "fixture has three 8-vertex prisms");
        Some(edited)
    })
}

/// One object with three model parts at volume offsets `(-25,-20,-4)`, `(-10,0,4)`
/// and `(25,20,0)`. The source `auto_drop` is on.
pub(super) fn parts_session() -> PlaterSession {
    let mut session = PlaterSession::load(parts_input()).unwrap();
    session.split_to_parts(0, 0).unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 3);
    assert_offset(&session, 0, [-25.0, -20.0, -4.0]);
    assert_offset(&session, 1, [-10.0, 0.0, 4.0]);
    assert_offset(&session, 2, [25.0, 20.0, 0.0]);
    session
}

pub(super) fn offset(session: &PlaterSession, volume: usize) -> [f64; 3] {
    let matrix = session.project().objects()[0].volumes()[volume]
        .transform()
        .to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

fn assert_offset(session: &PlaterSession, volume: usize, expected: [f64; 3]) {
    let actual = offset(session, volume);
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(a, e)| (a - e).abs() < 1e-9),
        "volume {volume}: {actual:?} != {expected:?}"
    );
}

fn assert_volumes(session: &PlaterSession, expected: [[f64; 3]; 3]) {
    for (volume, expected) in expected.into_iter().enumerate() {
        assert_offset(session, volume, expected);
    }
}

fn assert_native(label: &str, session: &mut PlaterSession) {
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native(label, session, oracle, 1);
}

#[test]
fn plater_align_parts_center_selection_like_native() {
    let mut session = parts_session();
    session
        .align_parts(
            (0, 0),
            &[0, 1],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Selection,
                coordinates: CoordinateType::World,
            },
        )
        .unwrap();
    // World x boxes are 130.5..140.5 and 145.5..155.5; union center 143 moves the first
    // part +7.5 and the second -7.5.
    assert_volumes(
        &session,
        [[-17.5, -20.0, -4.0], [-17.5, 0.0, 4.0], [25.0, 20.0, 0.0]],
    );
    assert_native("align-parts-center-x", &mut session);
}

#[test]
fn plater_align_parts_parent_center_like_native() {
    let mut session = parts_session();
    session
        .align_parts(
            (0, 0),
            &[1, 2],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Plate,
                coordinates: CoordinateType::World,
            },
        )
        .unwrap();
    // Parent box x 130.5..190.5 centers at 160.5; the selected two parts center at 168,
    // so both shift -7.5.
    assert_volumes(
        &session,
        [[-25.0, -20.0, -4.0], [-17.5, 0.0, 4.0], [17.5, 20.0, 0.0]],
    );
    assert_native("align-parts-parent-center-x", &mut session);
}

#[test]
fn plater_align_parts_parent_extremum_like_native() {
    let mut session = parts_session();
    session
        .align_parts(
            (0, 0),
            &[1, 2],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::XMin,
                parent: AlignParent::Plate,
                coordinates: CoordinateType::World,
            },
        )
        .unwrap();
    // Parent XMin is 130.5 and selected-parts XMin is 145.5: both selected parts move -15.
    assert_volumes(
        &session,
        [[-25.0, -20.0, -4.0], [-25.0, 0.0, 4.0], [10.0, 20.0, 0.0]],
    );
    assert_native("align-parts-parent-x-min", &mut session);
}

#[test]
fn plater_align_parts_z_min_ignores_auto_drop_like_native() {
    let mut session = parts_session();
    assert!(session.project().objects()[0].instances()[0].auto_drop());
    session
        .align_parts(
            (0, 0),
            &[0, 1, 2],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::ZMin,
                parent: AlignParent::Selection,
                coordinates: CoordinateType::World,
            },
        )
        .unwrap();
    // World z minima are 0, 8 and 4; union minimum 0 moves them 0, -8 and -4.
    // The parts branch of get_items_count returns before the Auto-Drop gate.
    assert_volumes(
        &session,
        [[-25.0, -20.0, -4.0], [-10.0, 0.0, -4.0], [25.0, 20.0, -4.0]],
    );
    assert_native("align-parts-z-min", &mut session);
}

#[test]
fn plater_distribute_parts_like_native() {
    let mut session = parts_session();
    session
        .distribute_parts(
            (0, 0),
            &[0, 1, 2],
            PartsSelectionMode::Volume,
            PartsDistribute {
                distribute_type: DistributeType::X,
                coordinates: CoordinateType::World,
            },
        )
        .unwrap();
    // Widths are 10, selection x 130.5..190.5, centers 135.5/150.5/185.5; interval is 25
    // and only interior volume 1 moves +10.
    assert_volumes(
        &session,
        [[-25.0, -20.0, -4.0], [0.0, 0.0, 4.0], [25.0, 20.0, 0.0]],
    );
    assert_native("distribute-parts-x", &mut session);
}

#[test]
fn plater_align_parts_follow_upstream_gates() {
    let mut session = parts_session();
    assert!(matches!(
        session.distribute_parts(
            (0, 0),
            &[0, 1],
            PartsSelectionMode::Volume,
            PartsDistribute {
                distribute_type: DistributeType::X,
                coordinates: CoordinateType::World,
            },
        ),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.align_parts(
            (0, 0),
            &[0],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Selection,
                coordinates: CoordinateType::World,
            },
        ),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.align_parts(
            (0, 0),
            &[0, 3],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Selection,
                coordinates: CoordinateType::World,
            },
        ),
        Err(SliceError::InvalidInput(_))
    ));
    // Parent alignment is a parts selection only in Volume mode upstream.
    assert!(matches!(
        session.align_parts(
            (0, 0),
            &[0, 1],
            PartsSelectionMode::Instance,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Plate,
                coordinates: CoordinateType::World,
            },
        ),
        Err(SliceError::InvalidInput(_))
    ));

    // Instance mode filters out the negative modifier, leaving only one model part.
    let mut multi = PlaterSession::load(read(MULTIVOLUME)).unwrap();
    assert_eq!(
        multi.project().objects()[0]
            .volumes()
            .iter()
            .map(|volume| volume.volume_type())
            .collect::<Vec<_>>(),
        vec![
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::NegativeVolume
        ]
    );
    assert!(matches!(
        multi.align_parts(
            (0, 0),
            &[0, 1],
            PartsSelectionMode::Instance,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Selection,
                coordinates: CoordinateType::World,
            },
        ),
        Err(SliceError::InvalidInput(_))
    ));
    // Volume mode includes both selected volumes and centers them together.
    multi
        .align_parts(
            (0, 0),
            &[0, 1],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Selection,
                coordinates: CoordinateType::World,
            },
        )
        .unwrap();
    assert_offset(&multi, 0, [5.0, 0.0, 0.0]);
    assert_offset(&multi, 1, [5.0, 0.0, 0.0]);

    // A part of a cut object is refused even when its solid volume is selected.
    let mut cut = PlaterSession::load(read(PRISM)).unwrap();
    cut.cut_with_plug(
        (0, 0),
        6.0,
        CutPlug {
            style: CutPlugStyle::Prism,
            shape: CutPlugShape::Circle,
            center: [135.5, 136.0],
            radius: 2.0,
            depth: 2.0,
            radius_tolerance: 0.2,
            height_tolerance: 0.2,
            z_angle: 0.0,
        },
        false,
    )
    .unwrap();
    for error in [
        cut.align_parts(
            (0, 0),
            &[0],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Selection,
                coordinates: CoordinateType::World,
            },
        )
        .unwrap_err(),
        cut.distribute_parts(
            (0, 0),
            &[0],
            PartsSelectionMode::Volume,
            PartsDistribute {
                distribute_type: DistributeType::X,
                coordinates: CoordinateType::World,
            },
        )
        .unwrap_err(),
    ] {
        assert!(matches!(error, SliceError::InvalidInput(_)), "{error:?}");
        assert!(
            error.to_string().contains("cut object"),
            "unexpected message: {error}"
        );
    }
}
