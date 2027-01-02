//! Worker-side section caps (`GLCanvas3D::_render_section_view_caps`, `MeshClipper`).

use std::collections::BTreeMap;

use crate::geometry::section_cut::{ClippingPlane, SectionCutOptions, cut_mesh};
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

struct Volume {
    key: VolumeKey,
    mesh: ProjectMesh,
    world: Transform3d,
    box3: Box3,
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

fn plane_box_offset(n: [f64; 3], (min, max): Box3, ratio: f64) -> f64 {
    let center = [
        (min[0] + max[0]) / 2.0,
        (min[1] + max[1]) / 2.0,
        (min[2] + max[2]) / 2.0,
    ];
    let radius = (((max[0] - min[0]) / 2.0).powi(2)
        + ((max[1] - min[1]) / 2.0).powi(2)
        + ((max[2] - min[2]) / 2.0).powi(2))
    .sqrt();
    n[0] * center[0] + n[1] * center[1] + n[2] * center[2] + radius - 2.0 * radius * ratio
}

/// `BoundingBoxBase::overlap`: x and y only.
fn overlaps(a: Box3, b: Box3) -> bool {
    a.1[0] >= b.0[0] && a.0[0] <= b.1[0] && a.1[1] >= b.0[1] && a.0[1] <= b.1[1]
}

fn extended_plate_box(plate: Box3) -> Box3 {
    let width = plate.1[0] - plate.0[0];
    let depth = plate.1[1] - plate.0[1];
    let half_x = width * 0.20;
    let half_y = depth * 0.03;
    let cx = (plate.0[0] + plate.1[0]) / 2.0;
    let cy = plate.0[1] - half_y;
    (
        [
            plate.0[0].min(cx - half_x),
            plate.0[1].min(cy - half_y),
            plate.0[2].min(-0.5),
        ],
        [
            plate.1[0].max(cx + half_x),
            plate.1[1].max(cy + half_y),
            plate.1[2].max(0.5),
        ],
    )
}

fn mesh_bounds(vertices: &[Point3d]) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    for p in vertices {
        for (a, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            min[a] = min[a].min(v);
            max[a] = max[a].max(v);
        }
    }
    (min, max)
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
    fn collect_volumes(&mut self, toolpaths: Option<Box3>) -> (Vec<Volume>, Option<Box3>) {
        let current = self
            .current_plate
            .min(self.plates.plates.len().saturating_sub(1));
        let current_plate = self
            .plates
            .plates
            .get(current)
            .map(|p| self.plates.plate_box(p.origin));
        let mut all_plates = None;
        for p in &self.plates.plates {
            let b = self.plates.plate_box(p.origin);
            let e = extended_plate_box(b);
            union_box(&mut all_plates, e.0, e.1);
        }
        let all_plates = all_plates.map(|(min, max)| {
            let radius =
                (((max[0] - min[0]) / 2.0).powi(2) + ((max[1] - min[1]) / 2.0).powi(2)).sqrt();
            let pad = 2.0 * radius;
            (
                [min[0] - pad, min[1] - pad, min[2]],
                [max[0] + pad, max[1] + pad, max[2]],
            )
        });
        let mut used_boxes = BTreeMap::new();
        let mut volumes = Vec::new();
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
            let (mesh, world) = {
                let volume = &self.project.objects()[oi].volumes()[vi];
                (
                    volume.mesh().clone(),
                    self.project.objects()[oi].instances()[ii]
                        .transform()
                        .then(volume.transform()),
                )
            };
            let local = if let Some(cached) = self.section_boxes.get(&(oi, vi))
                && cached.mesh.geometry_identity() == mesh.geometry_identity()
            {
                cached.clone()
            } else {
                let (min, max) = mesh_bounds(mesh.vertices());
                SectionLocalBox {
                    mesh: mesh.clone(),
                    min,
                    max,
                }
            };
            used_boxes.insert((oi, vi), local.clone());
            let box3 = transform_box(&local, world);
            volumes.push(Volume {
                key: (oi, ii, vi),
                mesh,
                world,
                box3,
            });
        }
        self.section_boxes = used_boxes;
        let mut first = None;
        let mut second = None;
        for v in &volumes {
            if current_plate.is_some_and(|plate| overlaps(v.box3, plate)) {
                union_box(&mut first, v.box3.0, v.box3.1);
            }
            if all_plates.is_some_and(|plate| overlaps(v.box3, plate)) {
                union_box(&mut second, v.box3.0, v.box3.1);
            }
        }
        let box3 = first.or(second).or(toolpaths);
        (volumes, box3)
    }

    /// Whole-session section caps: empty means clips nothing; otherwise first float is the world
    /// plane offset, followed by all cap triangles.
    pub fn section_caps(
        &mut self,
        normal: [f64; 3],
        ratio: f64,
        toolpath_box: Option<[[f64; 3]; 2]>,
    ) -> Result<Vec<f32>, SliceError> {
        let n = normalize(normal)?;
        let (volumes, box3) = self.collect_volumes(toolpath_box.map(|b| (b[0], b[1])));
        let Some(box3) = box3 else {
            return Ok(Vec::new());
        };
        let offset = plane_box_offset(n, box3, ratio);
        let plane = ClippingPlane::new(n, offset)?;
        let limiting = ClippingPlane::new([0.0, 0.0, 1.0], 0.001)?;
        let mut out = vec![offset as f32];
        let mut new_cuts = BTreeMap::new();
        let mut key = SectionKey {
            plane: [
                n[0].to_bits(),
                n[1].to_bits(),
                n[2].to_bits(),
                offset.to_bits(),
            ],
            matrix: [0; 16],
        };
        for v in volumes {
            let (oi, _, vi) = v.key;
            let volume_type = self.project.objects()[oi].volumes()[vi].volume_type();
            if volume_type != ProjectVolumeType::ModelPart || !plane_hits(&plane, v.box3) {
                continue;
            }
            let rows = *v.world.as_matrix();
            for (i, value) in rows.iter().flatten().enumerate() {
                key.matrix[i] = value.to_bits();
            }
            if let Some(cached) = self.section_cuts.get(&v.key)
                && cached.mesh.geometry_identity() == v.mesh.geometry_identity()
                && cached.key == key
            {
                new_cuts.insert(v.key, cached.clone());
                out.extend_from_slice(&cached.positions);
                continue;
            }
            let cut = cut_mesh(
                v.mesh.vertices(),
                v.mesh.triangles(),
                rows,
                plane,
                SectionCutOptions {
                    limiting_plane: Some(limiting),
                    fill: true,
                    contour_width: 0.0,
                },
            )?;
            let mut positions = Vec::new();
            for p in cut
                .islands
                .into_iter()
                .flat_map(|island| island.triangles)
                .flatten()
            {
                positions.extend_from_slice(&p);
            }
            new_cuts.insert(
                v.key,
                SectionVolumeCache {
                    mesh: v.mesh,
                    key,
                    positions: positions.clone(),
                },
            );
            out.extend_from_slice(&positions);
        }
        self.section_cuts = new_cuts;
        Ok(out)
    }
}
