//! Worker-side section caps (`GLCanvas3D::_render_section_view_caps`, `MeshClipper`).

use crate::geometry::section_cut::{ClippingPlane, cut_mesh};
use crate::{ProjectMesh, ProjectVolumeType, SliceError};

use super::PlaterSession;

#[derive(Clone)]
pub(super) struct SectionVolumeCache {
    mesh: ProjectMesh,
    key: SectionKey,
    positions: Vec<f32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct SectionKey {
    plane: [u64; 4],
    matrix: [u64; 16],
}

impl PlaterSession {
    fn section_plane(
        &self,
        normal: [f64; 3],
        ratio: f64,
    ) -> Result<(f64, Vec<(usize, usize, usize)>), SliceError> {
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if !len.is_finite() || len == 0.0 {
            return Err(SliceError::InvalidInput(
                "section plane normal is zero".into(),
            ));
        }
        let n = [normal[0] / len, normal[1] / len, normal[2] / len];
        let current = self
            .current_plate
            .min(self.plates.plates.len().saturating_sub(1));
        let plate_box = self
            .plates
            .plates
            .get(current)
            .map(|p| self.plates.plate_box(p.origin));
        let mut boxes = Vec::new();
        let mut volumes = Vec::new();
        let mut any_in_plate = false;
        let mut union = ([f64::MAX; 3], [f64::MIN; 3]);
        for (oi, object) in self.project.objects().iter().enumerate() {
            for (ii, instance) in object.instances().iter().enumerate() {
                for (vi, volume) in object.volumes().iter().enumerate() {
                    let world = instance.transform().then(volume.transform());
                    let mesh = volume.mesh();
                    let (mut min, mut max) = ([f64::MAX; 3], [f64::MIN; 3]);
                    for v in mesh.vertices() {
                        let p = world.transform_point(*v);
                        let p = [p.x as f32, p.y as f32, p.z as f32];
                        for a in 0..3 {
                            let q = f64::from(p[a]);
                            min[a] = min[a].min(q);
                            max[a] = max[a].max(q);
                        }
                    }
                    if !min[0].is_finite() {
                        continue;
                    }
                    boxes.push(((oi, ii, vi), min, max));
                    if let Some(plate) = &plate_box
                        && max[0] >= plate.0[0]
                        && min[0] <= plate.1[0]
                        && max[1] >= plate.0[1]
                        && min[1] <= plate.1[1]
                        && min[2] <= 0.0
                        && max[2] >= 0.0
                    {
                        any_in_plate = true;
                        for a in 0..3 {
                            union.0[a] = union.0[a].min(min[a]);
                            union.1[a] = union.1[a].max(max[a]);
                            volumes.push((oi, ii, vi));
                        }
                    }
                }
            }
        }
        if any_in_plate && !volumes.is_empty() {
            let center = [
                (union.0[0] + union.1[0]) / 2.0,
                (union.0[1] + union.1[1]) / 2.0,
                (union.0[2] + union.1[2]) / 2.0,
            ];
            let radius = (((union.1[0] - union.0[0]) / 2.0).powi(2)
                + ((union.1[1] - union.0[1]) / 2.0).powi(2)
                + ((union.1[2] - union.0[2]) / 2.0).powi(2))
            .sqrt();
            let offset = n[0] * center[0] + n[1] * center[1] + n[2] * center[2] + radius
                - 2.0 * radius * ratio;
            return Ok((offset, volumes));
        }
        let widened =
            self.plates
                .plates
                .iter()
                .fold(([f64::MAX; 2], [f64::MIN; 2]), |mut acc, p| {
                    let b = self.plates.plate_box(p.origin);
                    acc.0[0] = acc.0[0].min(b.0[0]);
                    acc.0[1] = acc.0[1].min(b.0[1]);
                    acc.1[0] = acc.1[0].max(b.1[0]);
                    acc.1[1] = acc.1[1].max(b.1[1]);
                    acc
                });
        let half = (((widened.1[0] - widened.0[0]) / 2.0).powi(2)
            + ((widened.1[1] - widened.0[1]) / 2.0).powi(2))
        .sqrt();
        let pad = 2.0 * half;
        let mut union = ([f64::MAX; 3], [f64::MIN; 3]);
        let mut volumes = Vec::new();
        for (key, min, max) in boxes {
            if widened.0[0].is_finite()
                && max[0] >= widened.0[0] - pad
                && min[0] <= widened.1[0] + pad
                && max[1] >= widened.0[1] - pad
                && min[1] <= widened.1[1] + pad
                && min[2] <= 0.0
                && max[2] >= 0.0
            {
                volumes.push(key);
                for a in 0..3 {
                    union.0[a] = union.0[a].min(min[a]);
                    union.1[a] = union.1[a].max(max[a]);
                }
            }
        }
        if volumes.is_empty() {
            return Ok((0.0, volumes));
        }
        let center = [
            (union.0[0] + union.1[0]) / 2.0,
            (union.0[1] + union.1[1]) / 2.0,
            (union.0[2] + union.1[2]) / 2.0,
        ];
        let radius = (((union.1[0] - union.0[0]) / 2.0).powi(2)
            + ((union.1[1] - union.0[1]) / 2.0).powi(2)
            + ((union.1[2] - union.0[2]) / 2.0).powi(2))
        .sqrt();
        let offset =
            n[0] * center[0] + n[1] * center[1] + n[2] * center[2] + radius - 2.0 * radius * ratio;
        Ok((offset, volumes))
    }

    /// Whole-session section caps: one `Vec<f32>` whose first float is the world plane offset,
    /// followed by all world-space cap triangles (9 floats each). Only model parts intersecting
    /// the current-plate box are cut; results are cached per volume.
    pub fn section_caps(&mut self, normal: [f64; 3], ratio: f64) -> Result<Vec<f32>, SliceError> {
        let (offset, selected) = self.section_plane(normal, ratio)?;
        let mut out = vec![offset as f32];
        let mut key = SectionKey {
            plane: [
                normal[0].to_bits(),
                normal[1].to_bits(),
                normal[2].to_bits(),
                offset.to_bits(),
            ],
            matrix: [0; 16],
        };
        for (oi, ii, vi) in selected {
            let Some(object) = self.project.objects().get(oi) else {
                continue;
            };
            let Some(instance) = object.instances().get(ii) else {
                continue;
            };
            let Some(volume) = object.volumes().get(vi) else {
                continue;
            };
            if volume.volume_type() != ProjectVolumeType::ModelPart {
                continue;
            }
            let mesh = volume.mesh().clone();
            let matrix = instance.transform().then(volume.transform());
            let rows = *matrix.as_matrix();
            for r in 0..4 {
                for c in 0..4 {
                    key.matrix[r * 4 + c] = rows[r][c].to_bits();
                }
            }
            if let Some(cached) = self.section_cuts.get(&(oi, ii, vi))
                && cached.mesh == mesh
                && cached.key == key
            {
                out.extend_from_slice(&cached.positions);
                continue;
            }
            let plane = ClippingPlane::new(normal.normalize3(), offset)?;
            let limiting = ClippingPlane::new([0.0, 0.0, 1.0], 0.001)?;
            let vertices: Vec<[f32; 3]> = mesh
                .vertices()
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect();
            let cut = cut_mesh(
                &vertices,
                mesh.triangles(),
                rows,
                plane,
                Some(limiting),
                true,
            )?;
            let mut positions = Vec::new();
            for island in cut.islands {
                for tri in island.triangles {
                    for p in tri {
                        positions.extend_from_slice(&p);
                    }
                }
            }
            self.section_cuts.insert(
                (oi, ii, vi),
                SectionVolumeCache {
                    mesh,
                    key,
                    positions: positions.clone(),
                },
            );
            out.extend_from_slice(&positions);
        }
        Ok(out)
    }
}

trait Normalize3 {
    fn normalize3(self) -> [f64; 3];
}
impl Normalize3 for [f64; 3] {
    fn normalize3(self) -> [f64; 3] {
        let len = (self[0] * self[0] + self[1] * self[1] + self[2] * self[2]).sqrt();
        [self[0] / len, self[1] / len, self[2] / len]
    }
}
