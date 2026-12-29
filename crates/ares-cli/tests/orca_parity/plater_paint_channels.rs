//! Typed paint channels across sessions, save and reload (`GLGizmoPainterBase` /
//! `GLGizmoMmuSegmentation`): channel edits replay into the saved project and
//! filament slot changes touch only Color paint.

use ares_core::{ConfigOverrides, FilamentSlotEdit, PaintChannel, PaintTool, ProjectVolumeType};

use super::{load, slice_session};

const PAINTED: &str = "tests/parity/painted-beam/painted-split-beam-on.3mf";

fn first_triangle(volume: &ares_core::ProjectVolume) -> (usize, [f32; 3]) {
    let triangle = volume.mesh().triangles()[0];
    let vertices = triangle.map(|index| {
        let point = volume.mesh().vertices()[index as usize];
        [point.x as f32, point.y as f32, point.z as f32]
    });
    let hit = std::array::from_fn(|axis| {
        (vertices[0][axis] + vertices[1][axis] + vertices[2][axis]) / 3.0
    });
    (0, hit)
}

fn saved_model_entries(project: &[u8]) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(project)).unwrap();
    (0..archive.len())
        .filter_map(|index| {
            let mut entry = archive.by_index(index).unwrap();
            if !entry.name().starts_with("3D/Objects/") {
                return None;
            }
            let mut text = String::new();
            std::io::Read::read_to_string(&mut entry, &mut text).unwrap();
            Some(text)
        })
        .collect()
}

fn saved_has_triangle_attributes(project: &[u8], attributes: &str) -> bool {
    saved_model_entries(project)
        .iter()
        .any(|text| text.lines().any(|line| line.contains(attributes)))
}

#[test]
fn painted_project_with_eighteen_filaments_saves_and_slices() {
    let mut session = load(PAINTED);
    for _ in 0..16 {
        session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
    }
    assert_eq!(session.filament_slots().slots.len(), 18);

    let (object_id, volume_id, triangle, hit) = {
        let object = &session.project().objects()[0];
        let volume = object
            .volumes()
            .iter()
            .find(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .unwrap();
        let (triangle, hit) = first_triangle(volume);
        (object.id(), volume.id(), triangle, hit)
    };
    session
        .paint_facets(
            (object_id, volume_id),
            PaintChannel::Color,
            (triangle, hit),
            (PaintTool::Triangle, 17),
        )
        .unwrap();
    session
        .release_paint(object_id, volume_id, PaintChannel::Color)
        .unwrap();

    let facets = session
        .painted_facets(object_id, volume_id, PaintChannel::Color)
        .unwrap();
    assert_eq!(facets.counts.len(), 33);
    assert_eq!(facets.counts[17], 1);

    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert!(
        saved_has_triangle_attributes(&saved, r#"paint_color="EC""#),
        "state 17 must use the extended nibble in paint_color"
    );
    let gcode = slice_session(&session, 1);
    assert!(!gcode.is_empty());
}

#[test]
fn paint_channel_state_ceilings_match_upstream() {
    let mut session = load(PAINTED);
    let (object_id, volume_id, triangle, hit) = {
        let object = &session.project().objects()[0];
        let volume = object
            .volumes()
            .iter()
            .find(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .unwrap();
        let (triangle, hit) = first_triangle(volume);
        (object.id(), volume.id(), triangle, hit)
    };
    let target = (object_id, volume_id);
    for (channel, max) in [
        (PaintChannel::Color, 32),
        (PaintChannel::Support, 2),
        (PaintChannel::Seam, 2),
        (PaintChannel::Fuzzy, 1),
    ] {
        session
            .paint_facets(target, channel, (triangle, hit), (PaintTool::Triangle, max))
            .unwrap();
        session.release_paint(target.0, target.1, channel).unwrap();
        assert!(
            session
                .paint_facets(
                    target,
                    channel,
                    (triangle, hit),
                    (PaintTool::Triangle, max + 1)
                )
                .is_err()
        );
        let facets = session
            .painted_facets(object_id, volume_id, channel)
            .unwrap();
        assert_eq!(facets.counts.len(), usize::from(max) + 1);
        assert_eq!(facets.counts[usize::from(max)], 1);
    }
}

#[test]
fn channel_edits_replay_and_slot_edits_touch_only_color() {
    let mut session = load(PAINTED);
    session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
    session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
    assert_eq!(session.filament_slots().slots.len(), 4);

    let (object_id, volume_id, triangle, hit) = {
        let object = &session.project().objects()[0];
        let volume = object
            .volumes()
            .iter()
            .find(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .unwrap();
        let (triangle, hit) = first_triangle(volume);
        (object.id(), volume.id(), triangle, hit)
    };
    let target = (object_id, volume_id);
    session
        .paint_facets(
            target,
            PaintChannel::Color,
            (triangle, hit),
            (PaintTool::Triangle, 4),
        )
        .unwrap();
    session
        .release_paint(target.0, target.1, PaintChannel::Color)
        .unwrap();
    session
        .paint_facets(
            target,
            PaintChannel::Support,
            (triangle, hit),
            (PaintTool::Triangle, 1),
        )
        .unwrap();
    session
        .release_paint(target.0, target.1, PaintChannel::Support)
        .unwrap();
    session
        .paint_facets(
            target,
            PaintChannel::Seam,
            (triangle, hit),
            (PaintTool::Triangle, 2),
        )
        .unwrap();
    session
        .release_paint(target.0, target.1, PaintChannel::Seam)
        .unwrap();
    session
        .paint_facets(
            target,
            PaintChannel::Fuzzy,
            (triangle, hit),
            (PaintTool::Triangle, 1),
        )
        .unwrap();
    session
        .release_paint(target.0, target.1, PaintChannel::Fuzzy)
        .unwrap();

    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert!(saved_has_triangle_attributes(
        &saved,
        r#"paint_supports="4" paint_seam="8" paint_color="1C" paint_fuzzy_skin="4""#
    ));

    let snapshot = session.snapshot();
    session.erase_paint(object_id, PaintChannel::Color);
    session.load_snapshot(&snapshot);

    session
        .edit_filament_slots(FilamentSlotEdit::Delete { slot: 2 })
        .unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert!(saved_has_triangle_attributes(
        &saved,
        r#"paint_supports="4" paint_seam="8" paint_color="0C" paint_fuzzy_skin="4""#
    ));
}
