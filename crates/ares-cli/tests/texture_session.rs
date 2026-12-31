use ares_core::texture_displacement::TextureProjectionMethod;
use ares_core::{ConfigOverrides, PaintTool, PlaterSession, ProjectVolumeType};
use std::path::PathBuf;

fn fixture() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/saved-texture-displacement/tex-ref.3mf");
    std::fs::read(path).unwrap()
}

fn model_part(session: &PlaterSession) -> (u32, u32, u32) {
    let object = &session.project().objects()[0];
    let part = object
        .volumes()
        .iter()
        .find(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .unwrap();
    (object.id(), part.id(), part.mesh().triangles().len() as u32)
}

#[test]
fn texture_layer_actions_and_bake() {
    let mut session = PlaterSession::load(fixture()).unwrap();
    let (object, part, triangles) = model_part(&session);
    let (layers, options) = session.texture_layers_and_options(object).unwrap();
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].slot, 0);
    assert!(options.pipeline_v2);

    assert_eq!(
        session.add_texture_layer(object, None).unwrap(),
        Some("Add texture displacement layer")
    );
    let (layers, options) = session.texture_layers_and_options(object).unwrap();
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[1].slot, 1);
    assert_eq!(options.active_slot, 1);

    let png = layers[0].image_data.clone().unwrap();
    assert_eq!(
        session
            .set_layer_texture(
                object,
                1,
                ares_core::TextureLibraryEntry {
                    name: "Bark".into(),
                    path: "resources/textures/Bark.png".into(),
                    image_data: png.clone(),
                },
            )
            .unwrap(),
        Some("Change texture displacement texture")
    );
    assert_eq!(
        session
            .import_custom_texture(
                object,
                1,
                ("Custom".into(), "/tmp/custom.png".into(), png.clone())
            )
            .unwrap(),
        Some("Change texture displacement texture")
    );
    let (layers, _) = session.texture_layers_and_options(object).unwrap();
    assert_eq!(layers[1].name, "Custom");
    assert_eq!(layers[1].path, "/tmp/custom.png");

    session.select_whole_model_texture(object, 1).unwrap();
    let painted = session.texture_painted_facets((object, part), 1).unwrap();
    assert_eq!(painted.counts[1], triangles);
    assert_eq!(
        session.move_texture_layer(object, 1, 0).unwrap(),
        Some("Reorder texture displacement layers")
    );
    let (layers, _) = session.texture_layers_and_options(object).unwrap();
    assert_eq!(layers[0].slot, 1);
    assert_eq!(layers[1].slot, 0);
    assert_eq!(
        session
            .texture_painted_facets((object, part), 0)
            .unwrap()
            .counts[1],
        triangles
    );

    let mut edited = layers[0].clone();
    edited.depth_mm = 1.25;
    edited.projection_method = TextureProjectionMethod::Triplanar;
    assert_eq!(
        session
            .set_texture_layer_settings(object, edited.clone())
            .unwrap(),
        None
    );
    let mut options = session.texture_layers_and_options(object).unwrap().1;
    options.v2_refine_mm = 1.0;
    options.v2_max_triangles_k = 0;
    assert_eq!(session.set_texture_options(object, options).unwrap(), None);

    assert_eq!(
        session.remove_texture_layer(object, 1).unwrap(),
        Some("Remove texture displacement layer")
    );
    assert_eq!(
        session.texture_layers_and_options(object).unwrap().0.len(),
        1
    );
    assert_eq!(
        session
            .texture_painted_facets((object, part), 1)
            .unwrap()
            .counts[1],
        0
    );

    assert_eq!(
        session.erase_whole_model_texture(object, 0).unwrap(),
        Some("Reset texture displacement selection")
    );
    assert_eq!(
        session
            .texture_painted_facets((object, part), 0)
            .unwrap()
            .counts[1],
        0
    );

    let mut progress_seen = 0;
    let mut progress = |_percent: i32| {
        progress_seen += 1;
        true
    };
    let error = session
        .bake_texture_displacement(object, Some(&mut progress))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "Nothing is painted, there is nothing to bake."
    );

    assert_eq!(
        session.select_whole_model_texture(object, 0).unwrap(),
        Some("Select whole model for texture displacement")
    );
    let mut progress = |_percent: i32| {
        progress_seen += 1;
        true
    };
    let outcome = session
        .bake_texture_displacement(object, Some(&mut progress))
        .unwrap();
    assert_eq!(outcome.undo_name, "Bake texture displacement");
    assert_eq!(outcome.committed_parts, 1);
    assert!(!outcome.canceled);
    assert!(progress_seen > 0);
    assert_eq!(
        session
            .texture_painted_facets((object, part), 0)
            .unwrap()
            .counts[1],
        0
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert!(!saved.is_empty());
}

#[test]
fn texture_painting_and_reset_names() {
    let mut session = PlaterSession::load(fixture()).unwrap();
    let (object, part, triangles) = model_part(&session);
    assert_eq!(
        PlaterSession::texture_paint_snapshot_name(false),
        "Paint texture displacement"
    );
    assert_eq!(
        PlaterSession::texture_paint_snapshot_name(true),
        "Erase texture displacement paint"
    );
    session.begin_texture_paint(object, 0).unwrap();
    let layer = session.texture_layers_and_options(object).unwrap().0[0].clone();
    let _ = layer;
    let hit = {
        let volume = session.project().objects()[0]
            .volumes()
            .iter()
            .find(|volume| volume.id() == part)
            .unwrap();
        let t = volume.mesh().triangles()[0];
        let v: Vec<[f32; 3]> = t
            .iter()
            .map(|&i| {
                let p = volume.mesh().vertices()[i as usize];
                [p.x as f32, p.y as f32, p.z as f32]
            })
            .collect();
        std::array::from_fn(|a| (v[0][a] + v[1][a] + v[2][a]) / 3.0)
    };
    session.erase_whole_model_texture(object, 0).unwrap();
    let painted = session
        .paint_texture_facets((object, part), 0, (0, hit), (PaintTool::Triangle, 1))
        .unwrap();
    assert!(painted.counts[1] >= 1);
    session.release_texture_paint(object, 0).unwrap();
    assert!(
        session
            .texture_painted_facets((object, part), 0)
            .unwrap()
            .counts[1]
            >= 1
    );
    assert!(triangles >= 1);
}

mod s5_fixture;
