//! Copy, cut, paste and group clone on the plater session
//! (`docs/architecture/web-plate-copy-paste.md`). Expected positions come from
//! `Selection.cpp:3293-3362` and the fixture geometry; Native slices the saved project and Ares
//! slices the same saved file.

use ares_core::{Clipboard, ConfigOverrides, PlaterSession};

use super::super::plater_archive::{read_entry, rewrite_archive};
use super::{assert_oracle_like_native, load};
use crate::runner::repo_root;

/// One 50 x 14 x 12 prism at (80, 50, 6) on a 270 x 270 bed.
const SINGLE: &str = "tests/parity/planar-cut/clone-single.3mf";
/// Two 50 x 14 x 12 prisms at (80, 50, 6) and (200, 80, 6) on one plate.
const TWO_OBJECTS: &str = "tests/parity/planar-cut/align-front-two-objects.3mf";
/// Ender-3, 220 x 220 bed, height 250: one cube at (110, 110, 5).
const ENDER3: &str = "tests/parity/orca_cli_ender3.3mf";
/// One prism with two instances: first instance centre (80, 50), second (200, 80).
const TWO_INSTANCE: &str = "tests/parity/planar-cut/clone-two-instance.3mf";
/// The second instance scaled 3x in Y at the same (80, 50) centre.
const TWO_INSTANCE_SCALED: &str = "tests/parity/planar-cut/clone-two-instance-scaled.3mf";
/// Ender-3, 220 x 220 bed: a 19 x 19 x 10 cube at (110, 110, 5).
const NINETEEN: &str = "tests/parity/planar-cut/clone-nineteen.3mf";

fn offset(session: &PlaterSession, object: usize, instance: usize) -> [f64; 3] {
    let matrix = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

fn assert_saved_like_native(label: &str, session: &PlaterSession, plate: u32) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let reloaded = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native(label, &reloaded, saved, plate);
}

#[test]
fn a_group_clone_slices_like_native_on_the_saved_project() {
    let mut session = load(TWO_OBJECTS);
    let mut clipboard = Clipboard::default();
    session
        .clone_objects(&[(1, 0), (0, 0)], 1, None, &mut clipboard)
        .unwrap();
    // bbox_all is x 55..225 (170) by y 43..87 (44), so shift_all = (0, 44); the nearest
    // empty cell for the first object is its start cell (80, 50); instance_shift for object 1
    // is (120, 30).
    assert_eq!(offset(&session, 2, 0), [80.0, 94.0, 6.0]);
    assert_eq!(offset(&session, 3, 0), [200.0, 124.0, 6.0]);
    assert_saved_like_native("copy-paste-group-clone", &session, 1);
}

#[test]
fn copying_and_pasting_one_object_slices_like_native() {
    let mut session = load(SINGLE);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    // Single arm: step 51 x 15 from (80, 50); the source cell is held, so (80, 35) is first.
    assert_eq!(offset(&session, 1, 0), [80.0, 35.0, 6.0]);
    assert_saved_like_native("copy-paste-single", &session, 1);
}

#[test]
fn cutting_and_pasting_a_selected_object_slices_like_native() {
    let mut session = load(TWO_OBJECTS);
    let mut clipboard = Clipboard::default();
    session.cut_objects(&[(0, 0)], &mut clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    session.paste_objects(&clipboard).unwrap();
    // The remaining object does not hold the start cell (80, 50).
    assert_eq!(offset(&session, 1, 0), [80.0, 50.0, 6.0]);
    assert_saved_like_native("copy-paste-cut", &session, 1);
}

#[test]
fn cutting_one_instance_then_pasting_slices_like_native() {
    let mut session = load(TWO_INSTANCE);
    let mut clipboard = Clipboard::default();
    session.cut_objects(&[(0, 1)], &mut clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(session.project().objects()[0].instances().len(), 1);
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects()[1].instances().len(), 1);
    assert_eq!(offset(&session, 1, 0), [200.0, 80.0, 6.0]);
    assert_saved_like_native("copy-paste-cut-instance", &session, 1);
}

#[test]
fn the_build_volume_epsilon_position_slices_like_native() {
    let mut session = load(NINETEEN);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    // Probe clone1: the epsilon adds the 19 mm grid's x = 210 column, changing the tie order
    // from (110, 130) without it to (90, 110).
    assert_eq!(offset(&session, 1, 0), [90.0, 110.0, 5.0]);
    assert_saved_like_native("copy-paste-epsilon", &session, 1);
}

#[test]
fn the_first_instance_hull_position_slices_like_native() {
    let mut session = load(TWO_INSTANCE_SCALED);
    let mut clipboard = Clipboard::default();
    session
        .copy_objects(&[(0, 0), (0, 1)], &mut clipboard)
        .unwrap();
    session.paste_objects(&clipboard).unwrap();
    // Probe clone1: the first instance's 50 x 14 hull leaves (80, 35) free for both instances.
    assert_eq!(offset(&session, 1, 0), [80.0, 35.0, 6.0]);
    assert_eq!(offset(&session, 1, 1), [80.0, 35.0, 6.0]);
    assert_saved_like_native("copy-paste-first-hull", &session, 1);
}

#[test]
fn pasting_on_the_second_plate_slices_that_plate_like_native() {
    let mut session = load(ENDER3);
    session.add_plate().unwrap();
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.select_plate(1).unwrap();
    session.paste_objects(&clipboard).unwrap();
    // Plate 2 origin 264 plus centre 110; z grounded from the build-volume centre 125 to 5.
    assert_eq!(offset(&session, 1, 0), [374.0, 110.0, 5.0]);
    assert_eq!(session.plates()[0].instances, vec![(0, 0)]);
    assert_eq!(session.plates()[1].instances, vec![(1, 0)]);
    assert_saved_like_native("copy-paste-plate-two", &session, 2);
}

const PARTS_TWO: &str = "tests/parity/planar-cut/clipboard-parts-two.3mf";
const MODIFIER: &str = "tests/parity/planar-cut/split-nonmodel-modifier.3mf";

/// The first object's solid pasted into the second one, which is turned, scaled and mirrored. The
/// first gets a modifier, since a copy of an object's only part is a copy of the object.
fn pasted_part() -> PlaterSession {
    let mut session = load(PARTS_TWO);
    let mut clipboard = Clipboard::default();
    load(MODIFIER)
        .copy_parts(&[(0, 0, 1)], &mut clipboard)
        .unwrap();
    session.paste_parts(0, 0, &clipboard).unwrap();
    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    session.paste_parts(1, 0, &clipboard).unwrap();
    session
}

/// Slices the live session and the reloaded file against Native on the saved file.
fn assert_session_and_saved_like_native(label: &str, session: &PlaterSession) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native(label, session, saved, 1);
    assert_saved_like_native(label, session, 1);
}

/// Only the saved project: the pasted part is at y = -19/3, which the file keeps to 9 digits
/// (`bbs_3mf.cpp:7151`), so the live session slices another number than Native reads.
#[test]
fn a_part_pasted_into_a_turned_scaled_mirrored_instance_slices_like_native() {
    assert_saved_like_native("paste-part", &pasted_part(), 1);
}

#[test]
fn an_object_with_its_first_part_deleted_slices_like_native() {
    let mut session = pasted_part();
    session.delete_volumes(&[(1, 0, 0)]).unwrap();
    assert_eq!(session.project().objects()[1].volumes().len(), 1);
    assert_session_and_saved_like_native("delete-part", &session);
}

const SECOND_COMPONENT: &str = r#"objectid="2" p:UUID="00010001-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 10 0 0"/>"#;
const SECOND_PART: &str = r#"<part id="2" subtype="modifier_part">
      <metadata key="name" value="cut-prism.stl"/>
      <metadata key="matrix" value="1 0 0 20 0 1 0 0 0 0 1 0 0 0 0 1"/>"#;
const OBJECT_SETTINGS: &str = r#"<metadata key="extruder" value="1"/>"#;

/// `split-nonmodel-modifier.3mf`, two equal meshes in one object, with every `from` replaced.
fn edited(replacements: &[(&str, &str)]) -> Vec<u8> {
    let input = std::fs::read(repo_root().join(MODIFIER)).unwrap();
    let entries = ["3D/3dmodel.model", "Metadata/model_settings.config"];
    for (from, _) in replacements {
        assert!(
            entries
                .iter()
                .any(|entry| read_entry(&input, entry).contains(from)),
            "{from}"
        );
    }
    rewrite_archive(&input, |name, text| {
        entries.contains(&name).then(|| {
            replacements
                .iter()
                .fold(text.to_owned(), |text, (from, to)| text.replace(from, to))
        })
    })
}

/// The lower of two solids has 5 walls, is turned by 90 degrees and ends 2 under the bed. Without
/// the upper one it is the object: the 5 walls replace the object's 3, its matrix moves into the
/// instance, and the object goes onto the bed. The oracle is that object written by hand: the
/// instance is at (80 + 10, 50, 6 - 14) and rises by 14.
#[test]
fn the_last_part_with_its_settings_and_position_slices_like_native() {
    let input = edited(&[
        (
            OBJECT_SETTINGS,
            r#"<metadata key="extruder" value="1"/><metadata key="wall_loops" value="3"/>"#,
        ),
        (
            SECOND_COMPONENT,
            r#"objectid="2" p:UUID="00010001-b206-40ff-9872-83e8017abed1" transform="0 1 0 -1 0 0 0 0 1 10 0 -14"/>"#,
        ),
        (
            SECOND_PART,
            r#"<part id="2" subtype="normal_part">
      <metadata key="name" value="cut-prism.stl"/>
      <metadata key="matrix" value="0 -1 0 10 1 0 0 0 0 0 1 -14 0 0 0 1"/>
      <metadata key="wall_loops" value="5"/>"#,
        ),
    ]);
    let oracle = edited(&[
        (
            OBJECT_SETTINGS,
            r#"<metadata key="extruder" value="1"/><metadata key="wall_loops" value="5"/>"#,
        ),
        (
            r#"    <component p:path="/3D/Objects/cut-prism.stl_1.model" objectid="2" p:UUID="00010001-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 10 0 0"/>
"#,
            "",
        ),
        (
            r#"    <part id="2" subtype="modifier_part">
      <metadata key="name" value="cut-prism.stl"/>
      <metadata key="matrix" value="1 0 0 20 0 1 0 0 0 0 1 0 0 0 0 1"/>
      <mesh_stat edges_fixed="0" degenerate_facets="0" facets_removed="0" facets_reversed="0" backwards_edges="0"/>
    </part>
"#,
            "",
        ),
        (
            r#"transform="1 0 0 0 1 0 0 0 1 80 50 6""#,
            r#"transform="0 1 0 -1 0 0 0 0 1 90 50 6""#,
        ),
    ]);
    let mut session = PlaterSession::load(input).unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
    session.delete_volumes(&[(0, 0, 0)]).unwrap();
    assert_oracle_like_native("last-part", &session, oracle, 1);
    assert_session_and_saved_like_native("last-part-saved", &session);
}
