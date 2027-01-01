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
    assert_eq!(
        layers[1].projection_method,
        TextureProjectionMethod::Triplanar
    );
    assert_eq!(options.active_slot, 1);

    let png = layers[0].image_data.clone().unwrap().bytes().to_vec();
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
    let (object, part, _) = model_part(&session);
    assert_eq!(
        PlaterSession::texture_paint_snapshot_name(false),
        "Paint texture displacement"
    );
    assert_eq!(
        PlaterSession::texture_paint_snapshot_name(true),
        "Erase texture displacement paint"
    );
    session.begin_texture_paint(object, 0).unwrap();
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
}

#[test]
fn texture_layer_active_slot_follows_swap_and_remove() {
    let mut session = PlaterSession::load(fixture()).unwrap();
    let (object, _, _) = model_part(&session);
    session.add_texture_layer(object, None).unwrap();
    session.add_texture_layer(object, None).unwrap();
    let (_, mut options) = session.texture_layers_and_options(object).unwrap();
    options.active_slot = 1;
    session.set_texture_options(object, options).unwrap();

    session.move_texture_layer(object, 1, 0).unwrap();
    let (layers, options) = session.texture_layers_and_options(object).unwrap();
    assert_eq!(
        layers.iter().map(|layer| layer.slot).collect::<Vec<_>>(),
        vec![1, 0, 2]
    );
    assert_eq!(options.active_slot, 0);

    session.remove_texture_layer(object, 0).unwrap();
    let (layers, options) = session.texture_layers_and_options(object).unwrap();
    assert_eq!(
        layers.iter().map(|layer| layer.slot).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(options.active_slot, 1);
}

#[test]
fn texture_displacement_round_trip_keeps_stored_json_bytes() {
    let input = fixture();
    let session = PlaterSession::load(input.clone()).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let json_member = |bytes: &[u8]| {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let name = (0..zip.len())
            .map(|index| zip.by_index(index).unwrap().name().to_owned())
            .find(|name| {
                name.starts_with("Metadata/texture_displacement/") && name.ends_with(".json")
            })
            .unwrap();
        let mut file = zip.by_name(&name).unwrap();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut data).unwrap();
        (name, data)
    };
    let (input_name, input_bytes) = json_member(&input);
    let (saved_name, saved_bytes) = json_member(&saved);
    let input_id = input_name
        .strip_prefix("Metadata/texture_displacement/")
        .unwrap()
        .strip_suffix(".json")
        .unwrap();
    let saved_id = saved_name
        .strip_prefix("Metadata/texture_displacement/")
        .unwrap()
        .strip_suffix(".json")
        .unwrap();
    let expected = String::from_utf8(input_bytes)
        .unwrap()
        .replace(
            &format!("Metadata/texture_displacement/{input_id}_0.png"),
            &format!("Metadata/texture_displacement/{saved_id}_0.png"),
        )
        .into_bytes();
    assert_eq!(saved_bytes, expected);
}

mod texture_window_bake;

fn texture_layer_key_sets(bytes: &[u8]) -> Vec<Vec<String>> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let name = (0..zip.len())
        .map(|index| zip.by_index(index).unwrap().name().to_owned())
        .find(|name| name.starts_with("Metadata/texture_displacement/") && name.ends_with(".json"))
        .unwrap();
    let mut file = zip.by_name(&name).unwrap();
    let mut data = String::new();
    std::io::Read::read_to_string(&mut file, &mut data).unwrap();
    let value: serde_json::Value = serde_json::from_str(&data).unwrap();
    value["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|layer| {
            let mut keys: Vec<String> = layer.as_object().unwrap().keys().cloned().collect();
            keys.sort();
            keys
        })
        .collect()
}

#[test]
fn changed_texture_layer_keeps_original_key_set() {
    let input = fixture();
    let expected = texture_layer_key_sets(&input);
    let mut session = PlaterSession::load(input).unwrap();
    let (object, _, _) = model_part(&session);
    let (layers, _) = session.texture_layers_and_options(object).unwrap();
    let mut changed = layers[0].clone();
    changed.depth_mm = 0.8;
    session.set_texture_layer_settings(object, changed).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(texture_layer_key_sets(&saved), expected);
}
