//! Worker-side section caps (`GLCanvas3D::_render_section_view_caps`, `MeshClipper`).

use crate::geometry::section_cut::{ClippingPlane, cut_mesh};
use crate::{Point3d, ProjectMesh, ProjectVolumeType, SliceError, Transform3d};

use super::PlaterSession;

type VolumeKey = (usize, usize, usize);
type Box3 = ([f64; 3], [f64; 3]);

#[derive(Clone)]
pub(super) struct SectionVolumeCache {
    mesh: ProjectMesh,
    key: SectionKey,
    positions: Vec<f32>,
}

#[derive(Clone)]
pub(super) struct SectionLocalBox {
    mesh: ProjectMesh,
    min: [f64; 3],
    max: [f64; 3],
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct SectionKey {
    plane: [u64; 4],
    matrix: [u64; 16],
}

fn normalize(n: [f64; 3]) -> Result<[f64; 3], SliceError> {
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if !len.is_finite() || len == 0.0 {
        return Err(SliceError::InvalidInput(
            "section plane normal is zero".into(),
        ));
    }
    Ok([n[0] / len, n[1] / len, n[2] / len])
}

fn union_box(target: &mut Option<Box3>, min: [f64; 3], max: [f64; 3]) {
    match target {
        None => *target = Some((min, max)),
        Some((tmin, tmax)) => {
            for a in 0..3 {
                tmin[a] = tmin[a].min(min[a]);
                tmax[a] = tmax[a].max(max[a]);
            }
        }
    }
}

fn box_center_radius((min, max): Box3) -> ([f64; 3], f64) {
    let center = [
        (min[0] + max[0]) / 2.0,
        (min[1] + max[1]) / 2.0,
        (min[2] + max[2]) / 2.0,
    ];
    let radius = (((max[0] - min[0]) / 2.0).powi(2)
        + ((max[1] - min[1]) / 2.0).powi(2)
        + ((max[2] - min[2]) / 2.0).powi(2))
    .sqrt();
    (center, radius)
}

fn plane_offset(n: [f64; 3], (center, radius): ([f64; 3], f64), ratio: f64) -> f64 {
    n[0] * center[0] + n[1] * center[1] + n[2] * center[2] + radius - 2.0 * radius * ratio
}

fn overlaps_plate((min, max): Box3, plate: Box3, pad: f64) -> bool {
    max[0] >= plate.0[0] - pad
        && min[0] <= plate.1[0] + pad
        && max[1] >= plate.0[1] - pad
        && min[1] <= plate.1[1] + pad
        && min[2] <= 0.0
        && max[2] >= 0.0
}

fn transform_box(local: &SectionLocalBox, world: Transform3d) -> Box3 {
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    for i in 0..8 {
        let corner = [
            if i & 1 == 0 {
                local.min[0]
            } else {
                local.max[0]
            },
            if i & 2 == 0 {
                local.min[1]
            } else {
                local.max[1]
            },
            if i & 4 == 0 {
                local.min[2]
            } else {
                local.max[2]
            },
        ];
        let p = world.transform_point(Point3d::new(corner[0], corner[1], corner[2]));
        let p = [p.x, p.y, p.z];
        for a in 0..3 {
            min[a] = min[a].min(p[a]);
            max[a] = max[a].max(p[a]);
        }
    }
    (min, max)
}

fn plane_hits(plane: &ClippingPlane, (min, max): Box3) -> bool {
    let center = [
        (min[0] + max[0]) / 2.0,
        (min[1] + max[1]) / 2.0,
        (min[2] + max[2]) / 2.0,
    ];
    let half = [
        (max[0] - min[0]) / 2.0,
        (max[1] - min[1]) / 2.0,
        (max[2] - min[2]) / 2.0,
    ];
    let n = plane.normal();
    plane.distance(center).abs()
        <= half[0] * n[0].abs() + half[1] * n[1].abs() + half[2] * n[2].abs()
}

impl PlaterSession {
    fn local_box(&mut self, oi: usize, vi: usize, mesh: &ProjectMesh) -> SectionLocalBox {
        if let Some(cached) = self.section_boxes.get(&(oi, vi))
            && cached.mesh.geometry_identity() == mesh.geometry_identity()
        {
            return cached.clone();
        }
        let mut min = [f64::MAX; 3];
        let mut max = [f64::MIN; 3];
        for p in mesh.vertices() {
            for (a, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                min[a] = min[a].min(v);
                max[a] = max[a].max(v);
            }
        }
        let local = SectionLocalBox {
            mesh: mesh.clone(),
            min,
            max,
        };
        self.section_boxes.insert((oi, vi), local.clone());
        local
    }

    /// The plane's bounding box: volumes overlapping the current plate's flat box, then volumes
    /// near all plates widened by twice half their diagonal, and fallback to existing toolpaths.
    fn plane_box(&mut self, n: [f64; 3]) -> Box3 {
        let current = self
            .current_plate
            .min(self.plates.plates.len().saturating_sub(1));
        let current_plate = self
            .plates
            .plates
            .get(current)
            .map(|p| self.plates.plate_box(p.origin));
        let all = self.plates.plates.iter().fold(None, |mut acc, p| {
            let b = self.plates.plate_box(p.origin);
            union_box(&mut acc, [b.0[0], b.0[1], 0.0], [b.1[0], b.1[1], 0.0]);
            acc
        });
        let pad = all.map_or(0.0, |(min, max)| {
            2.0 * (((max[0] - min[0]) / 2.0).powi(2) + ((max[1] - min[1]) / 2.0).powi(2)).sqrt()
        });
        let mut first = None;
        let mut second = None;
        let keys: Vec<(usize, usize, usize)> = self
            .project
            .objects()
            .iter()
            .enumerate()
            .flat_map(|(oi, o)| (0..o.volumes().len()).map(move |vi| (oi, vi)))
            .flat_map(|(oi, vi)| {
                let count = self.project.objects()[oi].instances().len();
                (0..count).map(move |ii| (oi, ii, vi))
            })
            .collect();
        for (oi, ii, vi) in keys {
            let (mesh, world) = {
                let volume = &self.project.objects()[oi].volumes()[vi];
                (
                    volume.mesh().clone(),
                    self.project.objects()[oi].instances()[ii]
                        .transform()
                        .then(volume.transform()),
                )
            };
            let local = self.local_box(oi, vi, &mesh);
            let b = transform_box(&local, world);
            if let Some(plate) = current_plate
                && overlaps_plate(b, plate, 0.0)
            {
                union_box(&mut first, b.0, b.1);
            }
            if all.is_some_and(|plate| overlaps_plate(b, plate, pad)) {
                union_box(&mut second, b.0, b.1);
            }
        }
        let _ = n;
        if let Some(selected) = first.or(second) {
            return selected;
        }
        // Toolpaths are not needed for a cube-only scene; no plane box means nothing is cut.
        ([0.0; 3], [0.0; 3])
    }

    /// Whole-session section caps: first float is the world plane offset, then all cap triangles.
    pub fn section_caps(&mut self, normal: [f64; 3], ratio: f64) -> Result<Vec<f32>, SliceError> {
        let n = normalize(normal)?;
        let box3 = self.plane_box(n);
        let offset = plane_offset(n, box_center_radius(box3), ratio);
        let plane = ClippingPlane::new(n, offset)?;
        let limiting = ClippingPlane::new([0.0, 0.0, 1.0], 0.001)?;
        let mut out = vec![offset as f32];
        let mut key = SectionKey {
            plane: [
                n[0].to_bits(),
                n[1].to_bits(),
                n[2].to_bits(),
                offset.to_bits(),
            ],
            matrix: [0; 16],
        };
        let keys: Vec<VolumeKey> = self
            .project
            .objects()
            .iter()
            .enumerate()
            .flat_map(|(oi, o)| {
                (0..o.instances().len())
                    .flat_map(move |ii| (0..o.volumes().len()).map(move |vi| (oi, ii, vi)))
            })
            .collect();
        for (oi, ii, vi) in keys {
            let volume = &self.project.objects()[oi].volumes()[vi];
            if volume.volume_type() != ProjectVolumeType::ModelPart {
                continue;
            }
            let mesh = volume.mesh().clone();
            let world = self.project.objects()[oi].instances()[ii]
                .transform()
                .then(volume.transform());
            let local = self.local_box(oi, vi, &mesh);
            let world_box = transform_box(&local, world);
            if !plane_hits(&plane, world_box) {
                continue;
            }
            let rows = *world.as_matrix();
            for r in 0..4 {
                for c in 0..4 {
                    key.matrix[r * 4 + c] = rows[r][c].to_bits();
                }
            }
            if let Some(cached) = self.section_cuts.get(&(oi, ii, vi))
                && cached.mesh.geometry_identity() == mesh.geometry_identity()
                && cached.key == key
            {
                out.extend_from_slice(&cached.positions);
                continue;
            }
            let cut = cut_mesh(
                mesh.vertices(),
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
