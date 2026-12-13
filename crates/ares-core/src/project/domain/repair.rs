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
use crate::{SliceError, project::export_stl::exact_cleanup_indexed_sliced};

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

type FaceCache = HashMap<usize, Vec<[u32; 3]>>;

impl ProjectVolume {
    fn repair_mesh(&mut self, cache: &mut FaceCache) -> Result<(), SliceError> {
        let geometry = self.mesh.geometry.clone();
        let key = std::ptr::from_ref(geometry.as_ref()) as usize;
        let faces = match cache.get(&key) {
            Some(faces) => faces.clone(),
            None => {
                let faces = repair_geometry(&geometry)?;
                cache.insert(key, faces.clone());
                faces
            }
        };
        if faces == geometry.triangles {
            return Ok(());
        }
        // Cleanup dropped or reordered faces. The port cannot remap
        // per-facet paint state, so refuse instead of misaligning it
        // (upstream remaps through its saved painting instead).
        // The 3MF loader stores one (usually empty) property string per
        // triangle, so only a non-empty entry is paint state to remap.
        if has_facet_state(self)
            || geometry
                .face_properties
                .iter()
                .any(|property| !property.is_empty())
        {
            return Err(unsupported(
                "mesh repair cannot remap facet paint state of a modified volume",
            ));
        }
        let replacement = Arc::new(geometry.with_triangles(faces));
        self.mesh.geometry = replacement.clone();
        self.mesh_preparation.set_geometry(replacement);
        Ok(())
    }
}

fn has_facet_state(volume: &ProjectVolume) -> bool {
    let mesh = &volume.mesh;
    [
        &mesh.supported_facets,
        &mesh.mmu_segmentation_facets,
        &mesh.fuzzy_skin_facets,
        &mesh.seam_facets,
    ]
    .iter()
    .any(|annotation| !annotation.mapping.is_empty() || !annotation.codes.is_empty())
}

fn repair_geometry(geometry: &MeshGeometry) -> Result<Vec<[u32; 3]>, SliceError> {
    if geometry
        .vertices
        .iter()
        .any(|point| !(point.x.is_finite() && point.y.is_finite() && point.z.is_finite()))
    {
        return Err(unsupported("mesh repair refuses non-finite vertices"));
    }
    let vertices: Vec<[f32; 3]> = geometry
        .vertices
        .iter()
        .map(|point: &Point3d| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    let mut faces: Vec<[usize; 3]> = geometry
        .triangles
        .iter()
        .map(|face| [face[0] as usize, face[1] as usize, face[2] as usize])
        .collect();
    exact_cleanup_indexed_sliced(&vertices, &mut faces)?;
    faces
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
        .collect()
}

fn unsupported(reason: &str) -> SliceError {
    SliceError::UnsupportedProjectFeature(reason.to_owned())
}
