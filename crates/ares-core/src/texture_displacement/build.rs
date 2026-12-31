//! `TextureDisplacement.cpp:2718-3026, 3495-3541`: the v2 bake entry point.

use crate::texture_bake::{
    DisplaceBounds, IndexedTriangleSet, PipelineMode, PipelineRequest, PipelineSettings, TriSoup,
    run_pipeline, to_indexed_triangle_set, to_soup,
};

use super::frame::{
    texture_displacement_bake_frame, texture_displacement_patch_frame,
    texture_displacement_vertex_normals,
};
use super::{
    BuildTextureDisplacementRequest, DecodedHeightTexture, LayerPoint, TextureBlendMode,
    TextureDisplacementLayer, Transform3d, blend_displacement, decode_height_texture,
    recommend_v2_resolution, sample_layer_height,
};

struct PreparedLayer {
    tex: DecodedHeightTexture,
    layer: TextureDisplacementLayer,
    center: [f32; 3],
    axis: [f32; 3],
    region: Option<IndexedTriangleSet>,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn point_triangle_distance_sq(p: [f32; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return dot(ap, ap);
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return dot(bp, bp);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        let q = [a[0] + v * ab[0], a[1] + v * ab[1], a[2] + v * ab[2]];
        let d = sub(p, q);
        return dot(d, d);
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return dot(cp, cp);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        let q = [a[0] + w * ac[0], a[1] + w * ac[1], a[2] + w * ac[2]];
        let d = sub(p, q);
        return dot(d, d);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let q = [
            b[0] + w * (c[0] - b[0]),
            b[1] + w * (c[1] - b[1]),
            b[2] + w * (c[2] - b[2]),
        ];
        let d = sub(p, q);
        return dot(d, d);
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    let q = [
        a[0] + ab[0] * v + ac[0] * w,
        a[1] + ab[1] * v + ac[1] * w,
        a[2] + ab[2] * v + ac[2] * w,
    ];
    let d = sub(p, q);
    dot(d, d)
}

fn region_contains(region: &IndexedTriangleSet, p: [f32; 3]) -> bool {
    const TOL: f32 = 0.05;
    region.indices.iter().any(|t| {
        point_triangle_distance_sq(
            p,
            region.vertices[t[0] as usize],
            region.vertices[t[1] as usize],
            region.vertices[t[2] as usize],
        ) <= TOL * TOL
    })
}

fn mesh_area(mesh: &IndexedTriangleSet) -> f64 {
    let mut area = 0.0f64;
    for t in &mesh.indices {
        let a = mesh.vertices[t[0] as usize];
        let b = mesh.vertices[t[1] as usize];
        let c = mesh.vertices[t[2] as usize];
        let n = cross(sub(b, a), sub(c, a));
        area += 0.5 * f64::from((n[0] * n[0] + (n[1] * n[1] + n[2] * n[2])).sqrt());
    }
    area
}

fn prepare_layers(
    mesh: &IndexedTriangleSet,
    layers: &[TextureDisplacementLayer],
    request: &BuildTextureDisplacementRequest<'_>,
) -> Vec<PreparedLayer> {
    let mut ordered: Vec<&TextureDisplacementLayer> = layers
        .iter()
        .filter(|l| l.slot >= 0 && (l.slot as usize) < 8)
        .collect();
    ordered.sort_by_key(|l| l.slot);
    let normals = texture_displacement_vertex_normals(mesh);
    let total_area = mesh_area(mesh);
    let mut prepared = Vec::new();
    for layer in ordered {
        let painted = &request.facets.painted[layer.slot as usize];
        if painted.is_empty() || layer.empty() {
            continue;
        }
        let tex = decode_height_texture(layer);
        if tex.empty() {
            continue;
        }
        let mut tri_indices = painted.clone();
        tri_indices.sort_unstable();
        tri_indices.dedup();
        let mut patch = mesh.clone();
        patch.indices = tri_indices
            .iter()
            .filter(|&&t| (t as usize) < mesh.indices.len())
            .map(|&t| mesh.indices[t as usize])
            .collect();
        if patch.indices.is_empty() {
            continue;
        }
        let (center, axis, _avg) = texture_displacement_patch_frame(&patch, &normals);
        let region = if patch.indices.len() < mesh.indices.len() {
            Some(patch.clone())
        } else if mesh_area(&patch) < 0.9999 * total_area {
            Some(patch)
        } else {
            None
        };
        prepared.push(PreparedLayer {
            tex,
            layer: layer.clone(),
            center,
            axis,
            region,
        });
    }
    prepared
}

#[inline]
fn layer_contains(prep: &PreparedLayer, pos: [f32; 3]) -> bool {
    match &prep.region {
        Some(region) => region_contains(region, pos),
        None => true,
    }
}

fn sample_height(prep: &PreparedLayer, pos: [f32; 3], normal: [f32; 3]) -> f32 {
    let point = LayerPoint {
        position: pos,
        normal,
        patch_center: prep.center,
        patch_axis: prep.axis,
        lscm_uv: None,
    };
    sample_layer_height(&prep.tex, &prep.layer, &point)
}

fn in_place_v2(
    base: &IndexedTriangleSet,
    request: &BuildTextureDisplacementRequest<'_>,
    flip_normals: bool,
) -> IndexedTriangleSet {
    let prepared = prepare_layers(base, request.layers, request);
    if prepared.is_empty() {
        return base.clone();
    }
    let mut excluded = vec![1u8; base.indices.len()];
    for layer in request.layers {
        if layer.slot < 0 || (layer.slot as usize) >= 8 {
            continue;
        }
        for &t in &request.facets.painted[layer.slot as usize] {
            if (t as usize) < excluded.len() {
                excluded[t as usize] = 0;
            }
        }
    }
    if excluded.iter().all(|&e| e != 0) {
        return base.clone();
    }
    let mut oriented = base.clone();
    if flip_normals {
        for t in &mut oriented.indices {
            t.swap(1, 2);
        }
    }
    let options = request.options;
    let auto_edge = options.v2_refine_mm <= 0.0;
    let auto_budget = options.v2_max_triangles_k < 0;
    let rec = if auto_edge || auto_budget {
        recommend_v2_resolution(&oriented, request.layers, &Transform3d::identity())
    } else {
        super::V2Resolution::default()
    };
    let mut settings = PipelineSettings::default();
    settings.refine_length = if auto_edge {
        f64::from(rec.edge_mm.max(0.05))
    } else {
        f64::from(options.v2_refine_mm.max(0.01))
    };
    settings.regularize = options.v2_regularize;
    settings.max_triangles = (if auto_budget {
        rec.budget_k.max(0)
    } else {
        options.v2_max_triangles_k
    })
    .max(0) as usize
        * 1000;
    settings.harvest_tol = (settings.refine_length / 32.0).clamp(0.005, 0.05);
    settings.preserve_untextured = true;
    settings.clamp_below_plate = true;
    settings.relocate = options.v2_relocate;
    settings.flip_edges = options.v2_flip_edges;
    settings.displace.amplitude = 1.0;
    settings.displace.symmetric = false;
    settings.displace.bottom_angle_limit = 0.0;
    settings.displace.top_angle_limit = 0.0;
    settings.displace.blend_normal_smoothing = 32;
    let mut bounds = DisplaceBounds {
        min: base.vertices.first().copied().unwrap_or([0.0; 3]),
        max: base.vertices.first().copied().unwrap_or([0.0; 3]),
    };
    for v in &base.vertices {
        for ((min, max), &value) in bounds.min.iter_mut().zip(bounds.max.iter_mut()).zip(v) {
            *min = min.min(value);
            *max = max.max(value);
        }
    }
    bounds.min[2] -= request.resting_drop;
    let sample = |pos: [f32; 3], _normal: [f32; 3], blend_normal: [f32; 3]| -> f32 {
        let mut total = 0.0f32;
        let mut any = false;
        for prep in &prepared {
            if !layer_contains(prep, pos) {
                continue;
            }
            let h = sample_height(prep, pos, blend_normal);
            let sign = if prep.layer.invert { -1.0 } else { 1.0 };
            let signed_h = (h - prep.layer.midlevel) * prep.layer.depth_mm * sign;
            let mode = if any {
                prep.layer.blend_mode
            } else {
                TextureBlendMode::Add
            };
            total = blend_displacement(total, signed_h, mode);
            any = true;
        }
        total
    };
    let mode = if settings.max_triangles > 0 {
        PipelineMode::Export
    } else {
        PipelineMode::Bake
    };
    let soup: TriSoup = to_soup(&oriented, &excluded);
    let pipeline_request = PipelineRequest {
        settings: &settings,
        bounds: &bounds,
        mode,
        face_excluded: &excluded,
        on_progress: None,
        color_sample: None,
    };
    let result = run_pipeline(&soup, sample, pipeline_request);
    if result.canceled || result.geometry.pos.is_empty() {
        return IndexedTriangleSet::default();
    }
    let mut out = to_indexed_triangle_set(&result.geometry, None);
    if out.indices.is_empty() {
        return base.clone();
    }
    if flip_normals {
        for t in &mut out.indices {
            t.swap(1, 2);
        }
    }
    out
}

pub fn build_texture_displacement(
    request: &BuildTextureDisplacementRequest<'_>,
) -> IndexedTriangleSet {
    let frame = texture_displacement_bake_frame(request.volume_to_world, request.anchor);
    if frame.approx_identity() {
        return in_place_v2(request.mesh, request, false);
    }
    let to_local = frame.inverse();
    let mirrored = frame.determinant_linear() < 0.0;
    let mut world = request.mesh.clone();
    for v in &mut world.vertices {
        let p = frame.apply_point([f64::from(v[0]), f64::from(v[1]), f64::from(v[2])]);
        *v = [p[0] as f32, p[1] as f32, p[2] as f32];
    }
    let mut out = in_place_v2(&world, request, mirrored);
    if out.vertices.is_empty() {
        return out;
    }
    for v in &mut out.vertices {
        let p = to_local.apply_point([f64::from(v[0]), f64::from(v[1]), f64::from(v[2])]);
        *v = [p[0] as f32, p[1] as f32, p[2] as f32];
    }
    out
}
