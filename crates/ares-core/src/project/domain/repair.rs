//! Transform-phase repair of loaded volume meshes
//! (`OrcaSlicer.cpp:4909,5246-5261`; `Model.cpp:3029-3048`).
//!
//! Every volume is offered to the existing single-shell exact cleanup
//! (`MeshRepair.cpp::repair_its` exact branch, shared with STL export),
//! plus the exact-planar hole fill that only this sliced route admits
//! (`docs/architecture/cli-repair-planar-hole-fill.md`).
//! Branches that port does not cover refuse loudly here instead of
//! silently slicing the unrepaired mesh.

use std::{collections::HashMap, sync::Arc};

use super::{ImportedStl, Point3d, Project, ProjectVolume, mesh::MeshGeometry};
use crate::{
    SliceError,
    project::{export_stl::exact_cleanup_indexed_sliced, facets_annotation::FacetsAnnotation},
};

impl Project {
    /// Repair every object volume (`OrcaSlicer.cpp:5247-5260` iterates all
    /// models, not only the plate being sliced).
    pub(crate) fn repair_volumes(&mut self) -> Result<(), SliceError> {
        let mut cache = HashMap::new();
        for object in &mut self.objects {
            for volume in &mut object.volumes {
                volume.repair_mesh(&mut cache)?;
            }
        }
        Ok(())
    }
}

impl ImportedStl {
    pub fn repair_volume(&mut self) -> Result<(), SliceError> {
        self.volume.repair_mesh(&mut HashMap::new())
    }
}

type CleanedGeometry = (Vec<Point3d>, Vec<[u32; 3]>, Vec<Vec<usize>>);

type FaceCache = HashMap<usize, CleanedGeometry>;

impl ProjectVolume {
    fn repair_mesh(&mut self, cache: &mut FaceCache) -> Result<(), SliceError> {
        let geometry = self.mesh.geometry.clone();
        let key = std::ptr::from_ref(geometry.as_ref()) as usize;
        let (vertices, faces, provenance) = match cache.get(&key) {
            Some(cached) => cached.clone(),
            None => {
                let cleaned = repair_geometry(&geometry)?;
                cache.insert(key, cleaned.clone());
                cleaned
            }
        };
        if faces == geometry.triangles && vertices.len() <= geometry.vertices.len() {
            return Ok(());
        }
        // Cleanup dropped faces. Leaf facet paint transplants by face
        // provenance (upstream remaps through its saved painting instead);
        // split paint and conflicting duplicate paint keep the refusal.
        let supported = remap_annotation(&self.mesh.supported_facets, &provenance)?;
        let mmu = remap_annotation(&self.mesh.mmu_segmentation_facets, &provenance)?;
        let fuzzy = remap_annotation(&self.mesh.fuzzy_skin_facets, &provenance)?;
        let seam = remap_annotation(&self.mesh.seam_facets, &provenance)?;
        let face_properties = remap_face_properties(&geometry.face_properties, &provenance);
        let replacement = Arc::new(geometry.with_triangles(vertices, faces, face_properties));
        self.mesh.supported_facets = supported;
        self.mesh.mmu_segmentation_facets = mmu;
        self.mesh.fuzzy_skin_facets = fuzzy;
        self.mesh.seam_facets = seam;
        self.mesh.geometry = replacement.clone();
        self.mesh_preparation.set_geometry(replacement);
        Ok(())
    }
}

fn remap_annotation(
    annotation: &FacetsAnnotation,
    provenance: &[Vec<usize>],
) -> Result<FacetsAnnotation, SliceError> {
    annotation.remap_onto(provenance).ok_or_else(|| {
        unsupported("mesh repair cannot remap facet paint state of a modified volume")
    })
}

fn remap_face_properties(properties: &[Box<str>], provenance: &[Vec<usize>]) -> Vec<Box<str>> {
    if properties.is_empty() {
        return Vec::new();
    }
    provenance
        .iter()
        .map(|group| match group.first() {
            Some(&source) => properties[source].clone(),
            // Filled faces have no source face; they carry the
            // default (empty) property. Facet annotations treat an
            // empty group the same way (no entry is remapped).
            None => Box::default(),
        })
        .collect()
}

fn repair_geometry(geometry: &MeshGeometry) -> Result<CleanedGeometry, SliceError> {
    if geometry
        .vertices
        .iter()
        .any(|point| !(point.x.is_finite() && point.y.is_finite() && point.z.is_finite()))
    {
        return Err(unsupported("mesh repair refuses non-finite vertices"));
    }
    let mut vertices: Vec<[f32; 3]> = geometry
        .vertices
        .iter()
        .map(|point: &Point3d| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    let mut faces: Vec<[usize; 3]> = geometry
        .triangles
        .iter()
        .map(|face| [face[0] as usize, face[1] as usize, face[2] as usize])
        .collect();
    let provenance = exact_cleanup_indexed_sliced(&mut vertices, &mut faces)?;
    // Repaired faces may no longer reference every loaded vertex
    // (cancelled duplicates, dropped shells); placement bounds must
    // follow the referenced vertices only, as upstream compacts
    // its point set in `clean_soup` (`MeshRepair.cpp:446-458`).
    let mut used = vec![false; vertices.len()];
    for face in &faces {
        for &index in face {
            used[index] = true;
        }
    }
    let mut remap = vec![0; vertices.len()];
    let mut compacted: Vec<[f32; 3]> = Vec::new();
    for (index, vertex) in vertices.iter().enumerate() {
        if used[index] {
            remap[index] = compacted.len();
            compacted.push(*vertex);
        }
    }
    for face in &mut faces {
        for index in face.iter_mut() {
            *index = remap[*index];
        }
    }
    vertices = compacted;
    let faces: Result<Vec<[u32; 3]>, SliceError> = faces
        .into_iter()
        .map(|face| {
            face.iter()
                .map(|&index| {
                    u32::try_from(index).map_err(|_| {
                        SliceError::InvalidInput("repaired facet index out of range".into())
                    })
                })
                .collect::<Result<Vec<u32>, SliceError>>()
                .map(|indices| [indices[0], indices[1], indices[2]])
        })
        .collect();
    let vertices: Vec<Point3d> = vertices
        .into_iter()
        .map(|[x, y, z]| Point3d::new(f64::from(x), f64::from(y), f64::from(z)))
        .collect();
    Ok((vertices, faces?, provenance))
}

fn unsupported(reason: &str) -> SliceError {
    SliceError::UnsupportedProjectFeature(reason.to_owned())
}
