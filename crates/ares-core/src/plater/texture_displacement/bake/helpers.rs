use super::PartResult;
use crate::ProjectMesh;
use crate::texture_displacement::{FacetsAnnotation, TextureDisplacementLayer};

pub(super) fn dominant_filament(entry: &crate::texture_displacement::PrintableColor) -> i32 {
    if entry.num * 2 >= entry.den {
        entry.a
    } else {
        entry.b
    }
}

pub(super) fn clear_lscm(layers: &mut [TextureDisplacementLayer]) {
    for layer in layers {
        layer.lscm_seam_edges.clear();
        layer.islands.clear();
        layer.island_groups.clear();
        layer.lscm_uv_overrides.clear();
    }
}

pub(super) fn mark_used(used: &mut [u8], color: &[u8]) {
    for &entry in color {
        if usize::from(entry) < used.len() {
            used[usize::from(entry)] = 1;
        }
    }
}

pub(super) fn remap_annotation(
    annotation: &FacetsAnnotation,
    old_vertices: &[[f32; 3]],
    old_triangles: &[[u32; 3]],
    new_vertices: &[[f32; 3]],
    new_triangles: &[[u32; 3]],
) -> FacetsAnnotation {
    if annotation.mapping.is_empty() {
        return FacetsAnnotation::default();
    }
    crate::project::facets_annotation::remap_painting(
        annotation,
        old_vertices,
        old_triangles,
        new_vertices,
        new_triangles,
    )
    .unwrap_or_default()
}

pub(super) fn merge_baked_colors(mesh: &mut ProjectMesh, colors: &[u8], filament_of: &[i32]) {
    let mut states = if !mesh.mmu_segmentation_facets.mapping.is_empty() {
        crate::project::facets_annotation::FacetSelector::deserialize(
            mesh,
            &mesh.mmu_segmentation_facets,
        )
        .map(|selector| selector.facet_states())
        .unwrap_or_else(|_| vec![0u8; colors.len()])
    } else {
        vec![0u8; colors.len()]
    };
    for (triangle, &value) in colors.iter().enumerate() {
        let index = usize::from(value);
        if index > 0 && index <= filament_of.len() && filament_of[index - 1] >= 0 {
            states[triangle] = (filament_of[index - 1] + 1).min(255) as u8;
        }
    }
    mesh.mmu_segmentation_facets = FacetsAnnotation::from_states(&states);
}

pub(super) fn clear_baked_texture_masks(
    mesh: &mut ProjectMesh,
    layers: &[TextureDisplacementLayer],
    topology_changed: bool,
) {
    if topology_changed {
        mesh.texture_displacement_facets = std::array::from_fn(|_| FacetsAnnotation::default());
        return;
    }
    for slot in 0..8 {
        if layers
            .iter()
            .any(|layer| layer.slot == slot as i32 && !layer.empty())
        {
            mesh.texture_displacement_facets[slot] = FacetsAnnotation::default();
        }
    }
}

pub(super) fn copy_rebuilt_paint(
    entry: &crate::ProjectVolume,
    result: &PartResult,
    new_mesh: &mut ProjectMesh,
) {
    let new_vertices: Vec<[f32; 3]> = result.mesh.vertices.to_vec();
    let old_vertices: Vec<[f32; 3]> = entry
        .mesh()
        .vertices()
        .iter()
        .map(|p| [p.x as f32, p.y as f32, p.z as f32])
        .collect();
    let remap = |annotation: &FacetsAnnotation| {
        remap_annotation(
            annotation,
            &old_vertices,
            entry.mesh().triangles(),
            &new_vertices,
            &result.mesh.indices,
        )
    };
    new_mesh.supported_facets = remap(&entry.mesh().supported_facets);
    new_mesh.seam_facets = remap(&entry.mesh().seam_facets);
    new_mesh.mmu_segmentation_facets = remap(&entry.mesh().mmu_segmentation_facets);
    new_mesh.fuzzy_skin_facets = remap(&entry.mesh().fuzzy_skin_facets);
}
