use ares_core::{
    ConfigOverrides, FilamentSlotEdit, MtlLookup, PaintChannel, PlaterSession,
    texture_import::{
        ExistingFilament, MeshRepairDecision, TexturePaintingSettings, do_auto_match,
        face_colors_to_painting, load_obj_textured_mesh,
    },
};
use serde_json::Value;

#[path = "texture_import/archive.rs"]
mod archive;
#[path = "texture_import/edge.rs"]
mod edge;
#[path = "texture_import/mix.rs"]
mod mix;
#[path = "texture_import/png_glb.rs"]
mod png_glb;
#[path = "texture_import/repair.rs"]
mod repair;

use archive::{archive_facets, archive_geometry};

const ROOT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/texture-import/"
);

fn probe(name: &str) -> Value {
    let json_path = format!("{ROOT}probe/{name}.json");
    let bytes = if std::path::Path::new(&json_path).exists() {
        std::fs::read(json_path).unwrap()
    } else {
        let compressed = std::fs::read(format!("{ROOT}probe/{name}.json.z")).unwrap();
        miniz_oxide::inflate::decompress_to_vec_zlib(&compressed).unwrap()
    };
    serde_json::from_slice(&bytes).unwrap()
}

fn resolver<'a>(files: &'a [(&'a str, &'a [u8])]) -> impl Fn(&str, &str) -> MtlLookup + 'a {
    move |_, name| {
        files
            .iter()
            .find(|(file, _)| *file == name)
            .map_or(MtlLookup::Missing, |(_, bytes)| {
                MtlLookup::Readable(bytes.to_vec())
            })
    }
}

fn settings() -> TexturePaintingSettings {
    TexturePaintingSettings {
        target_colors_num: 0,
        smooth_weight: 0.5,
        mesh_repair_decision: MeshRepairDecision::ImportWithoutRepair,
        ..TexturePaintingSettings::default()
    }
}

fn colors(probe: &Value) -> Vec<[u8; 3]> {
    probe
        .as_array()
        .unwrap()
        .iter()
        .map(|value| {
            [
                value[0].as_u64().unwrap() as u8,
                value[1].as_u64().unwrap() as u8,
                value[2].as_u64().unwrap() as u8,
            ]
        })
        .collect()
}

#[test]
fn vertex_colour_obj_loads_paints_matches_and_saves_like_the_window() {
    let input = std::fs::read(format!("{ROOT}vertex_colors.obj")).unwrap();
    let mesh = load_obj_textured_mesh(&input, "vertex_colors.obj", &|_, _| MtlLookup::Missing)
        .unwrap()
        .unwrap();
    let load = probe("vertex_colors-load");
    let probe_mesh = &load["texture_mesh"];
    assert_eq!(
        mesh.vertices.len(),
        probe_mesh["vertices"].as_array().unwrap().len()
    );
    for (index, vertex) in mesh.vertices.iter().enumerate() {
        for axis in 0..3 {
            assert_eq!(
                vertex[axis].to_bits(),
                (probe_mesh["vertices"][index][axis].as_f64().unwrap() as f32).to_bits()
            );
        }
    }
    assert_eq!(
        colors(&probe_mesh["precomputed_face_colors"]),
        mesh.precomputed_face_colors
    );
    assert_eq!(mesh.precomputed_vertex_colors.len(), 16);

    let painted = face_colors_to_painting(&mesh, &settings()).unwrap();
    let paint = probe("vertex_colors-paint-c0-s5");
    assert_eq!(
        colors(&paint["painted"]["face_colors"]),
        painted.face_colors
    );
    assert_eq!(
        colors(&paint["painted"]["cluster_colors"]),
        painted.cluster_colors
    );
    assert_eq!(painted.cluster_colors, vec![[0, 0, 255], [255, 0, 0]]);
    assert_eq!(painted.indices.len(), 24);
    let probe_indices = paint["painted"]["indices"].as_array().unwrap();
    for (index, face) in painted.indices.iter().enumerate() {
        for corner in 0..3 {
            assert_eq!(
                face[corner],
                probe_indices[index][corner].as_u64().unwrap() as u32
            );
        }
    }

    let existing = [ExistingFilament {
        kind: ares_core::texture_import::FilamentKind::ExistingPhysical,
        color: [
            f32::from(0x26_u8) / 255.0,
            f32::from(0xA6_u8) / 255.0,
            f32::from(0x9A_u8) / 255.0,
            1.0,
        ],
        hex: "#26A69A".into(),
        preset: String::new(),
        components: Vec::new(),
        ratios: Vec::new(),
    }];
    let state = do_auto_match(&painted.cluster_colors, &existing, true);
    assert_eq!(
        state
            .filaments
            .iter()
            .map(|filament| filament.hex.as_str())
            .collect::<Vec<_>>(),
        vec!["#26A69A", "#0000FF", "#FF0000"]
    );
    assert_eq!(
        state
            .matches
            .iter()
            .map(|matching| (matching.cluster_index, matching.filament_index))
            .collect::<Vec<_>>(),
        vec![(0, Some(1)), (1, Some(2))]
    );
    assert_eq!(
        paint["match"]["hexes"],
        serde_json::json!(
            state
                .filaments
                .iter()
                .map(|filament| filament.hex.clone())
                .collect::<Vec<_>>()
        )
    );

    let mut session =
        PlaterSession::load(std::fs::read(format!("{ROOT}vertex_plain.3mf")).unwrap()).unwrap();
    session
        .edit_filament_slots(FilamentSlotEdit::Delete { slot: 3 })
        .unwrap();
    session
        .edit_filament_slots(FilamentSlotEdit::Delete { slot: 2 })
        .unwrap();
    let object_id = session.project().objects()[0].id();
    let applied = session
        .apply_textured_mesh_import(object_id, &painted, &state)
        .unwrap();
    assert_eq!(applied.added_filaments, vec!["#0000FF", "#FF0000"]);
    assert_eq!(applied.extruder, Some(2));
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();

    let saved_facets = archive_facets(&saved);
    let reference_facets = archive_facets(&std::fs::read(format!("{ROOT}vertex2.3mf")).unwrap());
    assert_eq!(saved_facets.0, reference_facets.0);
    assert_eq!(saved_facets.1, reference_facets.1);
    assert_eq!(saved_facets.2, reference_facets.2);
    assert_eq!(saved_facets.3, reference_facets.3);
    let saved_geometry = archive_geometry(&saved);
    let reference_geometry =
        archive_geometry(&std::fs::read(format!("{ROOT}vertex2.3mf")).unwrap());
    assert_eq!(saved_geometry, reference_geometry);
    let apply = probe("vertex_colors-apply");
    let probe_states: Vec<u8> = apply["apply"]["facet_states"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_u64().unwrap() as u8)
        .collect();
    let expected_states: Vec<u8> = reference_facets
        .0
        .iter()
        .map(|text| if text == "0C" { 3 } else { 2 })
        .collect();
    assert_eq!(probe_states, expected_states);

    let reopened = PlaterSession::load(saved).unwrap();
    assert_eq!(reopened.filament_slots().slots.len(), 3);
    assert_eq!(reopened.filament_slots().slots[1].colour, "#0000FF");
    assert_eq!(
        reopened.project().objects()[0].volumes()[0]
            .painted_triangle_strings(PaintChannel::Color)
            .into_iter()
            .filter(|text| !text.is_empty())
            .count(),
        24
    );
}

#[test]
fn vertex_colour_split_crosses_the_cluster_boundary_like_the_probe() {
    let input = std::fs::read(format!("{ROOT}mixed_vertex_colors.obj")).unwrap();
    let mesh = load_obj_textured_mesh(&input, "mixed_vertex_colors.obj", &|_, _| {
        MtlLookup::Missing
    })
    .unwrap()
    .unwrap();
    let painted = face_colors_to_painting(
        &mesh,
        &TexturePaintingSettings {
            target_colors_num: 2,
            ..settings()
        },
    )
    .unwrap();
    let paint = probe("mixed_vertex_colors-paint");
    assert_eq!(
        colors(&paint["painted"]["face_colors"]),
        painted.face_colors
    );
    assert_eq!(painted.vertices.len(), 7);
    assert_eq!(painted.indices.len(), 6);
    for (index, vertex) in painted.vertices.iter().enumerate() {
        for axis in 0..3 {
            assert_eq!(
                vertex[axis].to_bits(),
                (paint["painted"]["vertices"][index][axis].as_f64().unwrap() as f32).to_bits()
            );
        }
    }
}

#[test]
fn mtl_colour_obj_loads_the_same_face_colours_as_the_probe() {
    let obj = std::fs::read(format!("{ROOT}test_two_color_sphere.obj")).unwrap();
    let mtl = std::fs::read(format!("{ROOT}test_two_color_sphere.mtl")).unwrap();
    let files = [("test_two_color_sphere.mtl", mtl.as_slice())];
    let mesh = load_obj_textured_mesh(&obj, "test_two_color_sphere.obj", &resolver(&files))
        .unwrap()
        .unwrap();
    let load = probe("test_two_color_sphere-load");
    let probe_mesh = &load["texture_mesh"];
    assert_eq!(
        colors(&probe_mesh["precomputed_face_colors"]),
        mesh.precomputed_face_colors
    );
    assert_eq!(
        mesh.vertices.len(),
        probe_mesh["vertices"].as_array().unwrap().len()
    );
    assert_eq!(
        mesh.indices.len(),
        probe_mesh["indices"].as_array().unwrap().len()
    );
    assert!(mesh.precomputed_vertex_colors.is_empty());
    assert!(mesh.precomputed_face_colors.contains(&[191, 63, 63]));
    assert!(mesh.precomputed_face_colors.contains(&[17, 53, 178]));
}

#[test]
fn auto_match_keeps_a_close_existing_filament_and_creates_new_ones_when_merge_is_off() {
    let existing = [ExistingFilament {
        kind: ares_core::texture_import::FilamentKind::ExistingPhysical,
        color: [1.0, 0.0, 0.0, 1.0],
        hex: "#FF0000".into(),
        preset: String::new(),
        components: Vec::new(),
        ratios: Vec::new(),
    }];
    let clusters = [[255, 0, 0], [0, 0, 255]];
    let merged = do_auto_match(&clusters, &existing, true);
    assert_eq!(
        merged
            .filaments
            .iter()
            .map(|filament| filament.hex.as_str())
            .collect::<Vec<_>>(),
        vec!["#FF0000", "#0000FF"]
    );
    assert_eq!(
        merged
            .matches
            .iter()
            .map(|matching| (matching.cluster_index, matching.filament_index))
            .collect::<Vec<_>>(),
        vec![(0, Some(0)), (1, Some(1))]
    );
    let separate = do_auto_match(&clusters, &existing, false);
    assert_eq!(
        separate
            .filaments
            .iter()
            .map(|filament| filament.hex.as_str())
            .collect::<Vec<_>>(),
        vec!["#FF0000", "#FF0000", "#0000FF"]
    );
    assert_eq!(
        separate
            .matches
            .iter()
            .map(|matching| (matching.cluster_index, matching.filament_index))
            .collect::<Vec<_>>(),
        vec![(0, Some(1)), (1, Some(2))]
    );
}

#[test]
fn mtl_colour_obj_paints_like_the_probe() {
    let obj = std::fs::read(format!("{ROOT}test_two_color_sphere.obj")).unwrap();
    let mtl = std::fs::read(format!("{ROOT}test_two_color_sphere.mtl")).unwrap();
    let files = [("test_two_color_sphere.mtl", mtl.as_slice())];
    let mesh = load_obj_textured_mesh(&obj, "test_two_color_sphere.obj", &resolver(&files))
        .unwrap()
        .unwrap();
    for (count, smooth, name) in [
        (0usize, 0u32, "test_two_color_sphere-paint-c0-s0"),
        (0, 5, "test_two_color_sphere-paint-c0-s5"),
        (0, 10, "test_two_color_sphere-paint-c0-s10"),
        (8, 5, "test_two_color_sphere-paint-c8-s5"),
    ] {
        let painted = face_colors_to_painting(
            &mesh,
            &TexturePaintingSettings {
                target_colors_num: count,
                smooth_weight: f64::from(smooth) / 10.0,
                ..settings()
            },
        )
        .unwrap();
        let probe = probe(name);
        let expected = &probe["painted"];
        assert_eq!(
            colors(&expected["cluster_colors"]),
            painted.cluster_colors,
            "{name}"
        );
        assert_eq!(
            colors(&expected["face_colors"]),
            painted.face_colors,
            "{name}"
        );
        assert_eq!(
            painted.vertices.len(),
            expected["vertices"].as_array().unwrap().len(),
            "{name}"
        );
        for (index, vertex) in painted.vertices.iter().enumerate() {
            let expected_vertex = [
                expected["vertices"][index][0].as_f64().unwrap() as f32,
                expected["vertices"][index][1].as_f64().unwrap() as f32,
                expected["vertices"][index][2].as_f64().unwrap() as f32,
            ];
            assert_eq!(*vertex, expected_vertex, "{name}: vertex {index}");
        }
        for (index, face) in painted.indices.iter().enumerate() {
            for corner in 0..3 {
                assert_eq!(
                    face[corner],
                    expected["indices"][index][corner].as_u64().unwrap() as u32,
                    "{name}"
                );
            }
        }
    }
}
