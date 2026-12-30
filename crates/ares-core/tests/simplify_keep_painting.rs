//! Simplify apply follows `keep_painting` (`GLGizmoSimplify.cpp:562-571`): off clears every
//! object volume's painting; on keeps the worked model part's exact four annotation maps through
//! `save_painting` / `restore_painting`, and leaves the new mesh unpainted when `save_painting`
//! returns nothing (non-model part or empty old mesh). The upstream probe comparison lives in
//! `orca_parity::simplify_paint`.

use std::io::Cursor;

use ares_core::{ConfigOverrides, PaintChannel, PlaterSession};

use super::simplify_painting_support::{
    model_maps_by_object, object_volumes, read_member, simplify_volume, with_all_painting,
    with_non_model_part,
};

fn saved_paint_attributes(session: &PlaterSession) -> Vec<String> {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let archive = zip::ZipArchive::new(Cursor::new(&saved)).unwrap();
    archive
        .file_names()
        .filter(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"))
        .map(|name| read_member(&saved, name))
        .collect()
}

fn paint_counts(session: &PlaterSession, object: u32, volumes: &[u32]) -> Vec<Vec<u32>> {
    volumes
        .iter()
        .map(|&volume| {
            session
                .painted_facets(object, volume, PaintChannel::Color)
                .unwrap()
                .counts
                .to_vec()
        })
        .collect()
}

#[test]
fn simplify_clears_painting_when_keep_painting_is_off() {
    let mut session = PlaterSession::load(with_all_painting()).unwrap();
    let (object, volumes) = object_volumes(&session);
    assert!(
        paint_counts(&session, object, &volumes)
            .iter()
            .flatten()
            .any(|&c| c > 0)
    );
    let simplified = simplify_volume(&session, 0, volumes[0]);
    let removed = session
        .apply_simplified_mesh(object, volumes[0], simplified, false)
        .unwrap();
    assert!(removed);
    for counts in paint_counts(&session, object, &volumes) {
        assert!(counts.iter().all(|&count| count == 0), "{counts:?}");
    }
    for model in saved_paint_attributes(&session) {
        for attribute in [
            "paint_color=",
            "paint_supports=",
            "paint_seam=",
            "paint_fuzzy_skin=",
        ] {
            assert!(!model.contains(attribute), "{attribute}");
        }
    }
}

#[test]
fn simplify_keep_painting_keeps_the_worked_parts_exact_maps() {
    let mut session = PlaterSession::load(with_all_painting()).unwrap();
    let (object, volumes) = object_volumes(&session);
    let simplified = simplify_volume(&session, 0, volumes[0]);
    let before = model_maps_by_object(&session);
    let removed = session
        .apply_simplified_mesh(object, volumes[0], simplified, true)
        .unwrap();
    assert!(!removed);
    let after = model_maps_by_object(&session);
    let worked = &after[&(volumes[0] as usize)];
    assert!(worked.values().any(|map| !map.is_empty()));
    assert_eq!(
        before[&(volumes[1] as usize)],
        after[&(volumes[1] as usize)],
        "other volume painting must stay"
    );
}

#[test]
fn simplify_keep_painting_non_model_part_leaves_new_mesh_unpainted() {
    let fixture = with_non_model_part(&with_all_painting());
    let mut session = PlaterSession::load(fixture).unwrap();
    let (object, volumes) = object_volumes(&session);
    let simplified = simplify_volume(&session, 0, volumes[0]);
    let before = model_maps_by_object(&session);
    let removed = session
        .apply_simplified_mesh(object, volumes[0], simplified, true)
        .unwrap();
    assert!(!removed);
    let after = model_maps_by_object(&session);
    let worked = &after[&(volumes[0] as usize)];
    assert!(worked.values().all(|map| map.is_empty()), "{worked:?}");
    assert_eq!(
        before[&(volumes[1] as usize)],
        after[&(volumes[1] as usize)],
        "other volume painting must stay"
    );
}
