use super::common::*;
use ares_core::PlaterSession;

const FIXTURES: &[(&str, &[u8])] = &[
    (
        "one-part",
        include_bytes!(
            "../../../../tests/parity/saved-texture-displacement/window-bake/one-part-input.3mf"
        ),
    ),
    (
        "two-parts",
        include_bytes!(
            "../../../../tests/parity/saved-texture-displacement/window-bake/two-parts-input.3mf"
        ),
    ),
    (
        "new-mixed-filaments",
        include_bytes!(
            "../../../../tests/parity/saved-texture-displacement/window-bake/new-mixed-filaments-input.3mf"
        ),
    ),
];

#[test]
fn window_preview_meshes_match_oracle() {
    let Some(probe) = probe() else { return };
    for &(case, input) in FIXTURES {
        let session = PlaterSession::load(input.to_vec()).unwrap();
        let object = session.project().objects()[0].id();
        let preview = session.preview_texture_displacement(object, None).unwrap();
        assert!(!preview.canceled, "{case}: preview canceled");
        assert_eq!(
            preview.parts.len(),
            if case == "two-parts" { 2 } else { 1 },
            "{case}"
        );
        for part in &preview.parts {
            let volume = session
                .texture_displacement_bake_volume(object, part.volume_id)
                .unwrap();
            let mut options = volume.options;
            if options.pipeline_v2 {
                options.v2_max_triangles_k = 0;
            }
            let encoded = probe_input(&ProbeInput {
                mesh: &volume.base_mesh,
                paint: &facets_entries(&volume.facets, volume.base_mesh.indices.len()),
                layers: &volume.layers,
                options: &options,
                volume_to_world: &volume.volume_to_world,
                anchor: Some(volume.texture_anchor),
                resting_drop: volume.resting_drop,
                color: None,
            });
            let expected = run_probe(&probe, &["s4_build".into()], &encoded);
            let vertex_count = u32::from_le_bytes(expected[0..4].try_into().unwrap()) as usize;
            let vertices_end = 4 + vertex_count * 12;
            let mut actual_vertices = Vec::new();
            push_u32(&mut actual_vertices, vertex_count as u32);
            for v in part.vertices.iter().flatten() {
                push_f32(&mut actual_vertices, *v);
            }
            assert_eq!(
                actual_vertices,
                expected[..vertices_end],
                "{case}: preview part {} vertices differ",
                part.volume_id
            );
            let index_count =
                u32::from_le_bytes(expected[vertices_end..vertices_end + 4].try_into().unwrap())
                    as usize;
            let mut oracle_indices = Vec::with_capacity(index_count);
            for chunk in expected[vertices_end + 4..].as_chunks::<12>().0 {
                oracle_indices.push([
                    u32::from_le_bytes(chunk[0..4].try_into().unwrap()),
                    u32::from_le_bytes(chunk[4..8].try_into().unwrap()),
                    u32::from_le_bytes(chunk[8..12].try_into().unwrap()),
                ]);
            }
            let mut actual_indices = part.indices.clone();
            if part.runs.is_empty() {
                assert_eq!(
                    actual_indices, oracle_indices,
                    "{case}: preview part {} indices differ",
                    part.volume_id
                );
            } else {
                actual_indices.sort_unstable();
                oracle_indices.sort_unstable();
                assert_eq!(
                    actual_indices, oracle_indices,
                    "{case}: preview part {} triangles differ",
                    part.volume_id
                );
            }
        }
    }
}

fn facets_entries(
    facets: &ares_core::texture_displacement::TextureDisplacementFacetsData,
    triangles: usize,
) -> [Vec<(u32, String)>; 8] {
    std::array::from_fn(|slot| {
        (0..triangles)
            .filter_map(|triangle| {
                facets.slots[slot]
                    .triangle_as_string(triangle)
                    .map(|text| (triangle as u32, text))
            })
            .collect()
    })
}
