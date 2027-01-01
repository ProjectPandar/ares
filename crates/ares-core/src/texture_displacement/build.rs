//! `TextureDisplacement.cpp:2718-2944, 3027-3076, 3495-3541`: the v2 bake entry point.

use std::sync::Arc;

use crate::Transform3d;
use crate::project::facets_annotation::tree::{
    Node, build_tree, closest_facet_f32, within_distance_f32,
};
use crate::texture_bake::{
    ColorSampleFn, DisplaceBounds, FACE_UNPAINTED, IndexedTriangleSet, PipelineMode,
    PipelineProgressFn, PipelineRequest, PipelineSettings, TriSoup, run_pipeline,
    to_indexed_triangle_set, to_soup,
};
use crate::{Point3d, ProjectMesh};

use super::color_ops::{despeckle_triangle_colors, merge_small_color_regions};
use super::frame::texture_displacement_bake_frame;
use super::{
    BuildTextureDisplacementRequest, TextureBlendMode, blend_displacement, recommend_v2_resolution,
};

mod geometry;
use geometry::{
    PrepareMode, SlotPatch, Vec3f, area_3d_f64, compact_patch, compactify_vertices, cross3,
    layer_active, norm3, normalized3, prepare_layers, sample_color_at, sample_height, slot_patch,
    sub3,
};

struct PaintedData {
    vertices: Vec<Vec3f>,
    indices: Vec<[u32; 3]>,
    tree: Vec<Node>,
}

fn painted_closest(
    data: &PaintedData,
    point: Vec3f,
    foot: Option<&mut Vec3f>,
    normal: Option<&mut Vec3f>,
) -> f32 {
    let mut hit_point = [0.0; 3];
    let (distance, hit) = closest_facet_f32(
        &data.vertices,
        &data.indices,
        &data.tree,
        point,
        &mut hit_point,
    );
    if let Some(out) = foot {
        *out = hit_point;
    }
    if let Some(out) = normal {
        let n = if hit < data.indices.len() {
            let t = data.indices[hit];
            let a = data.vertices[t[0] as usize];
            let b = data.vertices[t[1] as usize];
            let c = data.vertices[t[2] as usize];
            normalized3(cross3(sub3(b, a), sub3(c, a))).unwrap_or([0.0, 0.0, 1.0])
        } else {
            [0.0, 0.0, 1.0]
        };
        *out = n;
    }
    distance
}

fn in_place_v2(
    input: &IndexedTriangleSet,
    request: &mut BuildTextureDisplacementRequest<'_>,
    flip_normals: bool,
) -> IndexedTriangleSet {
    let mut mesh = input.clone();
    compactify_vertices(&mut mesh);
    if mesh.vertices.is_empty() || mesh.indices.is_empty() {
        return mesh;
    }
    let project_mesh = ProjectMesh::new(
        mesh.vertices
            .iter()
            .map(|v| Point3d::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2])))
            .collect(),
        mesh.indices.clone(),
        Vec::new(),
    );
    let slots: [SlotPatch; 8] =
        std::array::from_fn(|slot| slot_patch(&project_mesh, &request.facets.slots[slot]));
    let prepared = prepare_layers(
        &project_mesh,
        &mesh,
        &slots,
        request.layers,
        PrepareMode {
            need_color: false,
            quantize_pure_present: false,
        },
    );
    if prepared.is_empty() {
        return mesh;
    }
    let mut excluded = vec![1u8; mesh.indices.len()];
    let mut painted_pieces = IndexedTriangleSet::default();
    for slot in &slots {
        if !slot.has_data {
            continue;
        }
        for &source in &slot.source {
            if source < excluded.len() {
                excluded[source] = 0;
            }
        }
        let compact = compact_patch(&slot.patch);
        let offset = painted_pieces.vertices.len() as u32;
        painted_pieces.vertices.extend_from_slice(&compact.vertices);
        for t in compact.indices {
            painted_pieces
                .indices
                .push([t[0] + offset, t[1] + offset, t[2] + offset]);
        }
    }
    if excluded.iter().all(|&e| e != 0) || painted_pieces.indices.is_empty() {
        return mesh;
    }
    let data = Arc::new(PaintedData {
        tree: build_tree(&painted_pieces.vertices, &painted_pieces.indices),
        vertices: painted_pieces.vertices.clone(),
        indices: painted_pieces.indices.clone(),
    });
    let want_color = request
        .color
        .as_ref()
        .is_some_and(|color| color.out_triangle.is_some());
    let quantize = request.color.as_ref().map(|color| color.quantize);
    let quantize_pure = request.color.as_ref().and_then(|color| color.quantize_pure);
    let despeckle_passes = request
        .color
        .as_ref()
        .map_or(0, |color| color.despeckle_passes);
    let min_color_region_mm2 = request
        .color
        .as_ref()
        .map_or(0.0, |color| color.min_color_region_mm2);
    let color_prepared = if want_color {
        prepare_layers(
            &project_mesh,
            &mesh,
            &slots,
            request.layers,
            PrepareMode {
                need_color: true,
                quantize_pure_present: quantize_pure.is_some(),
            },
        )
    } else {
        Vec::new()
    };
    let color_sampler = |position: Vec3f, normal: Vec3f| -> i32 {
        let Some(quantize) = quantize else { return -1 };
        let mut result = -1;
        for prep in &color_prepared {
            let Some(rgb) = sample_color_at(prep, position, normal) else {
                continue;
            };
            let quantizer = if prep.pure {
                quantize_pure.unwrap_or(quantize)
            } else {
                quantize
            };
            let index = quantizer(rgb);
            if index >= 0 {
                result = index;
            }
        }
        result
    };
    let color_sample_ref: Option<&ColorSampleFn> = want_color.then_some(&color_sampler);
    let mut settings = PipelineSettings::default();
    let options = request.options;
    let auto_edge = options.v2_refine_mm <= 0.0;
    let auto_budget = options.v2_max_triangles_k < 0;
    let rec = if auto_edge || auto_budget {
        recommend_v2_resolution(&mesh, request.layers, &Transform3d::IDENTITY)
    } else {
        super::V2Resolution::default()
    };
    settings.refine_length = if auto_edge {
        0.05f64.max(f64::from(rec.edge_mm))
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
    let mut included_area = 0.0f64;
    for (i, &excluded_face) in excluded.iter().enumerate() {
        if excluded_face == 0 {
            let t = mesh.indices[i];
            let a = mesh.vertices[t[0] as usize];
            let b = mesh.vertices[t[1] as usize];
            let c = mesh.vertices[t[2] as usize];
            included_area += 0.5 * f64::from(norm3(cross3(sub3(b, a), sub3(c, a))));
        }
    }
    let pieces_area = area_3d_f64(&painted_pieces);
    if pieces_area < included_area * (1.0 - 1e-4) {
        let painted = Arc::clone(&data);
        settings.painted = Some(Box::new(move |point: Vec3f| {
            painted.tree.is_empty()
                || within_distance_f32(
                    &painted.vertices,
                    &painted.indices,
                    &painted.tree,
                    point,
                    0.05f32 * 0.05,
                )
        }));
    }
    let all_painted = excluded.iter().all(|&e| e == 0);
    if settings.painted.is_some() || !all_painted {
        let painted = Arc::clone(&data);
        settings.paint_within = Some(Box::new(move |point: &[f64; 3], radius: f64| {
            let p = [point[0] as f32, point[1] as f32, point[2] as f32];
            !painted.tree.is_empty()
                && within_distance_f32(
                    &painted.vertices,
                    &painted.indices,
                    &painted.tree,
                    p,
                    (radius * radius) as f32,
                )
        }));
    }
    let mut bounds = DisplaceBounds {
        min: mesh.vertices.first().copied().unwrap_or([0.0; 3]),
        max: mesh.vertices.first().copied().unwrap_or([0.0; 3]),
    };
    for v in &mesh.vertices {
        for ((min, max), &value) in bounds.min.iter_mut().zip(bounds.max.iter_mut()).zip(v) {
            *min = min.min(value);
            *max = max.max(value);
        }
    }
    bounds.min[2] -= request.resting_drop;
    let sample = |position: Vec3f, _normal: Vec3f, blend_normal: Vec3f| -> f32 {
        let mut total = 0.0f32;
        let mut any = false;
        for prep in &prepared {
            if !layer_active(prep, position) {
                continue;
            }
            let h = sample_height(prep, position, blend_normal);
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
    let mut oriented = mesh.clone();
    if flip_normals {
        for t in &mut oriented.indices {
            t.swap(1, 2);
        }
    }
    let mode = if settings.max_triangles > 0 {
        PipelineMode::Export
    } else {
        PipelineMode::Bake
    };
    let soup: TriSoup = to_soup(&oriented, &excluded);
    let mut result = {
        let mut progress_cb = request.progress.as_deref_mut().map(|progress| {
            move |_stage: &str, fraction: f64| -> bool {
                let percent = (fraction * 100.0) as i32;
                progress(percent.clamp(0, 99))
            }
        });
        let on_progress: Option<&mut PipelineProgressFn<'_>> = progress_cb
            .as_mut()
            .map(|callback| callback as &mut PipelineProgressFn<'_>);
        let pipeline_request = PipelineRequest {
            settings: &settings,
            bounds: &bounds,
            mode,
            face_excluded: &excluded,
            on_progress,
            color_sample: color_sample_ref,
        };
        run_pipeline(&soup, sample, pipeline_request)
    };
    if result.canceled || result.geometry.pos.is_empty() {
        return IndexedTriangleSet::default();
    }
    if let Some(stats) = request.stats.as_deref_mut() {
        stats.triangles_refined = result.triangles_refined;
        stats.triangles_budget = result.triangles_budget;
        stats.budget_limited = result.budget_limited;
    }
    let mut face_color = std::mem::take(&mut result.face_color);
    let mut out = to_indexed_triangle_set(&result.geometry, Some(&mut face_color));
    if out.indices.is_empty() {
        return mesh;
    }
    if flip_normals {
        for t in &mut out.indices {
            t.swap(1, 2);
        }
    }
    if want_color {
        let mut out_color = vec![0u8; out.indices.len()];
        let mut max_depth = 0.0f32;
        for layer in request.layers {
            max_depth = max_depth.max(layer.depth_mm.abs());
        }
        let relief_tol = max_depth + 0.05f32;
        let mut palette = vec![-1i32; out.indices.len()];
        let have_face_mask = face_color.len() == out.indices.len();
        for (i, t) in out.indices.iter().enumerate() {
            let a = out.vertices[t[0] as usize];
            let b = out.vertices[t[1] as usize];
            let c = out.vertices[t[2] as usize];
            let centroid = [
                (a[0] + b[0] + c[0]) / 3.0,
                (a[1] + b[1] + c[1]) / 3.0,
                (a[2] + b[2] + c[2]) / 3.0,
            ];
            let mut foot = centroid;
            let mut base_normal = [0.0, 0.0, 1.0];
            let d2 = painted_closest(&data, centroid, Some(&mut foot), Some(&mut base_normal));
            if !color_face_allowed(
                have_face_mask.then_some(face_color.as_slice()),
                i,
                all_painted,
                d2,
                relief_tol,
            ) {
                continue;
            }
            palette[i] = color_sampler(foot, base_normal);
        }
        let simplified = result.simplified;
        despeckle_triangle_colors(
            &out,
            &mut palette,
            if simplified { 0 } else { despeckle_passes },
        );
        merge_small_color_regions(&out, &mut palette, min_color_region_mm2);
        for (i, &filament) in palette.iter().enumerate() {
            if filament >= 0 {
                out_color[i] = (filament + 1).min(255) as u8;
            }
        }
        if let Some(out_triangle) = request
            .color
            .as_mut()
            .and_then(|color| color.out_triangle.as_deref_mut())
        {
            *out_triangle = out_color;
        }
    }
    out
}

fn color_face_allowed(
    face_mask: Option<&[i32]>,
    index: usize,
    all_painted: bool,
    distance_sq: f32,
    relief_tol: f32,
) -> bool {
    match face_mask {
        Some(mask) => mask[index] != FACE_UNPAINTED,
        None => all_painted || distance_sq < relief_tol * relief_tol,
    }
}

fn is_approx_identity(m: &[[f64; 4]; 4]) -> bool {
    let mut difference = 0.0f64;
    let mut norm = 0.0f64;
    let mut identity_norm = 0.0f64;
    for (r, row) in m.iter().enumerate() {
        for (c, &value) in row.iter().enumerate() {
            let id = if r == c { 1.0 } else { 0.0 };
            difference += (value - id) * (value - id);
            norm += value * value;
            identity_norm += id * id;
        }
    }
    difference <= 1e-24 * norm.min(identity_norm)
}

pub fn build_texture_displacement(
    request: &mut BuildTextureDisplacementRequest<'_>,
) -> IndexedTriangleSet {
    let frame = texture_displacement_bake_frame(request.volume_to_world, request.anchor);
    if is_approx_identity(frame.as_matrix()) {
        return in_place_v2(request.mesh, request, false);
    }
    let to_local = frame
        .try_inverse_affine()
        .expect("bake frame is invertible");
    let mirrored = frame.linear_determinant() < 0.0;
    let mut world = request.mesh.clone();
    for v in &mut world.vertices {
        let p = frame.transform_point(Point3d::new(
            f64::from(v[0]),
            f64::from(v[1]),
            f64::from(v[2]),
        ));
        *v = [p.x as f32, p.y as f32, p.z as f32];
    }
    let mut out = in_place_v2(&world, request, mirrored);
    if out.vertices.is_empty() {
        return out;
    }
    for v in &mut out.vertices {
        let p = to_local.transform_point(Point3d::new(
            f64::from(v[0]),
            f64::from(v[1]),
            f64::from(v[2]),
        ));
        *v = [p.x as f32, p.y as f32, p.z as f32];
    }
    out
}
