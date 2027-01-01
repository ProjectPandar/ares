use super::slice3_image::make_texture;
use ares_core::texture_bake::IndexedTriangleSet;
use ares_core::texture_displacement::{
    BuildTextureDisplacementRequest, FacetsAnnotation, LayerImage, TextureBakeStats,
    TextureDisplacementFacetsData, TextureDisplacementLayer, TextureDisplacementOptions,
    TextureProjectionMethod, Transform3d, build_texture_displacement,
};

fn box_mesh(size: f32) -> IndexedTriangleSet {
    let s = size;
    let vertices = vec![
        [0.0, 0.0, 0.0],
        [s, 0.0, 0.0],
        [s, s, 0.0],
        [0.0, s, 0.0],
        [0.0, 0.0, s],
        [s, 0.0, s],
        [s, s, s],
        [0.0, s, s],
    ];
    let indices = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    IndexedTriangleSet { vertices, indices }
}

fn setup() -> (
    IndexedTriangleSet,
    Vec<TextureDisplacementLayer>,
    TextureDisplacementFacetsData,
    TextureDisplacementOptions,
) {
    let mesh = box_mesh(80.0);
    let layer = TextureDisplacementLayer {
        slot: 0,
        image_data: Some(LayerImage::new(make_texture(8, 8, false))),
        depth_mm: 2.0,
        tiling_scale: 40.0,
        projection_method: TextureProjectionMethod::Triplanar,
        ..Default::default()
    };
    let slots: [FacetsAnnotation; 8] = std::array::from_fn(|slot| {
        if slot == 0 {
            FacetsAnnotation::from_triangle_strings([(2usize, "4".to_owned()), (3, "4".to_owned())])
        } else {
            FacetsAnnotation::default()
        }
    });
    let options = TextureDisplacementOptions {
        pipeline_v2: true,
        v2_refine_mm: 6.0,
        v2_max_triangles_k: 1000,
        ..Default::default()
    };
    (
        mesh,
        vec![layer],
        TextureDisplacementFacetsData { slots },
        options,
    )
}

#[test]
fn slice3_progress_and_cancel() {
    let (mesh, layers, facets, options) = setup();
    let mut seen = Vec::new();
    let mut progress = |percent: i32| {
        seen.push(percent);
        true
    };
    let mut stats = TextureBakeStats::default();
    let mut request = BuildTextureDisplacementRequest {
        mesh: &mesh,
        layers: &layers,
        facets: &facets,
        options: &options,
        volume_to_world: &Transform3d::IDENTITY,
        resting_drop: 0.0,
        anchor: None,
        color: None,
        stats: Some(&mut stats),
        progress: Some(&mut progress),
    };
    let result = build_texture_displacement(&mut request);
    assert!(!result.indices.is_empty());
    assert!(!seen.is_empty(), "pipeline reported no progress");
    assert!(
        seen.iter().all(|&p| (0..=99).contains(&p)),
        "progress out of range: {seen:?}"
    );
    assert!(stats.triangles_refined > 0);
    assert!(stats.triangles_budget >= stats.triangles_refined || stats.budget_limited);

    let (mesh, layers, facets, options) = setup();
    let mut cancelled = |_percent: i32| false;
    let mut stats = TextureBakeStats::default();
    let mut request = BuildTextureDisplacementRequest {
        mesh: &mesh,
        layers: &layers,
        facets: &facets,
        options: &options,
        volume_to_world: &Transform3d::IDENTITY,
        resting_drop: 0.0,
        anchor: None,
        color: None,
        stats: Some(&mut stats),
        progress: Some(&mut cancelled),
    };
    let result = build_texture_displacement(&mut request);
    assert!(result.vertices.is_empty() && result.indices.is_empty());
}
