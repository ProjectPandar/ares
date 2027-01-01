//! Geometry, patch and AABB-tree helpers for the v2 bake.

use crate::ProjectMesh;
use crate::project::facets_annotation::tree::{Node, build_tree, closest_facet_f32};
use crate::project::facets_annotation::{FacetSelector, FacetsAnnotation};
use crate::texture_bake::IndexedTriangleSet;

use super::super::frame::{texture_displacement_patch_frame, texture_displacement_vertex_normals};

use super::super::{
    DecodedHeightTexture, LayerPoint, TextureDisplacementLayer, TextureProjectionMethod,
    UvTransform, analyze_texture_detail, box_plane_xy, box_plane_xz, box_plane_yz,
    decode_height_texture, project_cylindrical, project_spherical, project_uv_projective,
    sample_layer_color, triplanar_weights,
};

pub(super) type Vec3f = [f32; 3];

fn dot(a: Vec3f, b: Vec3f) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

pub(super) fn sub3(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn cross3(a: Vec3f, b: Vec3f) -> Vec3f {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(super) fn normalized3(v: Vec3f) -> Option<Vec3f> {
    let length = norm3(v);
    (length > 0.0).then(|| [v[0] / length, v[1] / length, v[2] / length])
}

pub(super) fn norm3(v: Vec3f) -> f32 {
    (v[0] * v[0] + (v[1] * v[1] + v[2] * v[2])).sqrt()
}

pub(super) fn area_3d(mesh: &IndexedTriangleSet) -> f32 {
    let mut area = 0.0f32;
    for t in &mesh.indices {
        let a = mesh.vertices[t[0] as usize];
        let b = mesh.vertices[t[1] as usize];
        let c = mesh.vertices[t[2] as usize];
        area += 0.5f32 * norm3(cross3(sub3(b, a), sub3(c, a)));
    }
    area
}

pub(super) fn area_3d_f64(mesh: &IndexedTriangleSet) -> f64 {
    let mut area = 0.0f64;
    for t in &mesh.indices {
        let a = mesh.vertices[t[0] as usize];
        let b = mesh.vertices[t[1] as usize];
        let c = mesh.vertices[t[2] as usize];
        area += 0.5 * f64::from(norm3(cross3(sub3(b, a), sub3(c, a))));
    }
    area
}

pub(super) fn compactify_vertices(mesh: &mut IndexedTriangleSet) {
    let mut map = vec![0i32; mesh.vertices.len()];
    for t in &mesh.indices {
        for &vertex in t {
            map[vertex as usize] = 1;
        }
    }
    let mut last = 0i32;
    for (i, mapped) in map.iter_mut().enumerate() {
        if *mapped != 0 {
            if last < i as i32 {
                mesh.vertices[last as usize] = mesh.vertices[i];
            }
            *mapped = last;
            last += 1;
        }
    }
    if (mesh.vertices.len() as i32) - last > 0 {
        mesh.vertices.truncate(last as usize);
        mesh.vertices.shrink_to_fit();
        for t in &mut mesh.indices {
            for vertex in t {
                *vertex = map[*vertex as usize] as u32;
            }
        }
    }
}

pub(super) fn compact_patch(patch: &IndexedTriangleSet) -> IndexedTriangleSet {
    let mut map = vec![-1i32; patch.vertices.len()];
    let mut vertices = Vec::with_capacity(patch.vertices.len());
    let mut indices = Vec::with_capacity(patch.indices.len());
    for t in &patch.indices {
        let mut new_t = [0u32; 3];
        for (corner, &vi) in t.iter().enumerate() {
            if map[vi as usize] < 0 {
                map[vi as usize] = vertices.len() as i32;
                vertices.push(patch.vertices[vi as usize]);
            }
            new_t[corner] = map[vi as usize] as u32;
        }
        indices.push(new_t);
    }
    IndexedTriangleSet { vertices, indices }
}

pub(super) struct SlotPatch {
    pub(super) has_data: bool,
    pub(super) patch: IndexedTriangleSet,
    pub(super) source: Vec<usize>,
}

pub(super) fn slot_patch(mesh: &ProjectMesh, annotation: &FacetsAnnotation) -> SlotPatch {
    if annotation.mapping.is_empty() {
        return SlotPatch {
            has_data: false,
            patch: IndexedTriangleSet::default(),
            source: Vec::new(),
        };
    }
    let selector = FacetSelector::deserialize(mesh, annotation).expect("texture paint selector");
    let selected = selector.strict_facets(1);
    SlotPatch {
        has_data: true,
        patch: IndexedTriangleSet {
            vertices: selected.vertices,
            indices: selected.triangles,
        },
        source: selected.source_triangles,
    }
}

pub(super) struct Region {
    vertices: Vec<Vec3f>,
    indices: Vec<[u32; 3]>,
    tree: Vec<Node>,
}

impl Region {
    fn new(patch: &IndexedTriangleSet) -> Self {
        Self {
            vertices: patch.vertices.clone(),
            indices: patch.indices.clone(),
            tree: build_tree(&patch.vertices, &patch.indices),
        }
    }

    pub(super) fn contains(&self, point: Vec3f) -> bool {
        const ON_PATCH_TOL: f32 = 0.05;
        let mut foot = [0.0; 3];
        let (distance, hit) =
            closest_facet_f32(&self.vertices, &self.indices, &self.tree, point, &mut foot);
        (0.0..=ON_PATCH_TOL * ON_PATCH_TOL).contains(&distance) && hit < self.indices.len()
    }
}

pub(super) struct PreparedLayer {
    pub(super) tex: DecodedHeightTexture,
    pub(super) layer: TextureDisplacementLayer,
    pub(super) center: Vec3f,
    pub(super) axis: Vec3f,
    pub(super) transform: UvTransform,
    pub(super) region: Option<Region>,
    pub(super) pure: bool,
}

#[derive(Clone, Copy)]
pub(super) struct PrepareMode {
    pub(super) need_color: bool,
    pub(super) quantize_pure_present: bool,
}

pub(super) fn prepare_layers(
    mesh: &ProjectMesh,
    base: &IndexedTriangleSet,
    slots: &[SlotPatch; 8],
    layers: &[TextureDisplacementLayer],
    mode: PrepareMode,
) -> Vec<PreparedLayer> {
    let PrepareMode {
        need_color,
        quantize_pure_present,
    } = mode;
    let mut ordered: Vec<&TextureDisplacementLayer> = layers
        .iter()
        .filter(|layer| layer.slot >= 0 && (layer.slot as usize) < 8)
        .collect();
    ordered.sort_by_key(|layer| layer.slot);
    let normals = texture_displacement_vertex_normals(base);
    let mesh_area = area_3d(base);
    let mut prepared = Vec::new();
    for layer in ordered {
        if need_color && !layer.color_enabled {
            continue;
        }
        let slot = &slots[layer.slot as usize];
        if !slot.has_data || slot.patch.indices.is_empty() {
            continue;
        }
        let tex = decode_height_texture(layer);
        if tex.empty() || (need_color && !tex.has_color()) {
            continue;
        }
        let (center, axis, _) = texture_displacement_patch_frame(&slot.patch, &normals);
        let region =
            (area_3d(&slot.patch) < 0.9999f32 * mesh_area).then(|| Region::new(&slot.patch));
        let pure = need_color && quantize_pure_present && analyze_texture_detail(layer).flat_colors;
        let aspect = if tex.height > 0 {
            tex.width as f32 / tex.height as f32
        } else {
            1.0
        };
        let transform = UvTransform::new(layer, aspect, false);
        prepared.push(PreparedLayer {
            tex,
            layer: layer.clone(),
            center,
            axis,
            transform,
            region,
            pure,
        });
    }
    let _ = mesh;
    prepared
}

pub(super) fn layer_active(prep: &PreparedLayer, position: Vec3f) -> bool {
    match &prep.region {
        Some(region) => region.contains(position),
        None => true,
    }
}

pub(super) fn sample_color_at(
    prep: &PreparedLayer,
    position: Vec3f,
    normal: Vec3f,
) -> Option<Vec3f> {
    if !layer_active(prep, position) {
        return None;
    }
    let point = LayerPoint {
        position,
        normal,
        patch_center: prep.center,
        patch_axis: prep.axis,
        lscm_uv: None,
    };
    sample_layer_color(&prep.tex, &prep.layer, &point)
}

pub(super) fn sample_height(prep: &PreparedLayer, position: Vec3f, normal: Vec3f) -> f32 {
    let texture = &prep.tex;
    if texture.empty() {
        return 0.0;
    }
    let layer = &prep.layer;
    let xf = &prep.transform;
    let sample_at =
        |planar: [f32; 2]| texture.sample(xf.apply(planar), layer.tile_enabled, layer.tile_method);
    match layer.projection_method {
        TextureProjectionMethod::Cylindrical => {
            return sample_at(project_cylindrical(position, prep.center, prep.axis));
        }
        TextureProjectionMethod::Spherical => {
            return sample_at(project_spherical(position, prep.center));
        }
        TextureProjectionMethod::ViewProjected => {
            if layer.view_project_projective {
                let Some(uv) = project_uv_projective(&layer.view_project_matrix, position) else {
                    return 0.0;
                };
                return texture.sample(uv, layer.tile_enabled, layer.tile_method);
            }
            return sample_at([
                dot(position, layer.view_project_right),
                -dot(position, layer.view_project_up),
            ]);
        }
        TextureProjectionMethod::Lscm
        | TextureProjectionMethod::ModelUv
        | TextureProjectionMethod::Triplanar => {}
    }
    let mut w = triplanar_weights(normal);
    let w_sum = w[0] + w[1] + w[2];
    if w_sum < 1e-8 {
        return sample_at(box_plane_xy(position, normal[2]));
    }
    w = [w[0] / w_sum, w[1] / w_sum, w[2] / w_sum];
    w[0] * sample_at(box_plane_yz(position, normal[0]))
        + w[1] * sample_at(box_plane_xz(position, normal[1]))
        + w[2] * sample_at(box_plane_xy(position, normal[2]))
}
