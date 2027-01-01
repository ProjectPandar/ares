//! Face tessellation over `cadmpeg-tessellate`, plus OrcaSlicer-parity shims
//! for `EdgeCarrier::Free` planar `POLY_LOOP` faces (`FACETED_BREP`) and
//! `ProceduralSurfaceDefinition::Subset` (`RECTANGULAR_TRIMMED_SURFACE`).

use std::collections::HashMap;

use cadmpeg_ir::{
    CadIr,
    geometry::{ProceduralSurfaceDefinition, SolvedSurfaceGeometry, SurfaceGeometry},
    ids::{
        CoedgeId, EdgeId, FaceId, LoopId, PointId, ProceduralSurfaceId, RegionId, ShellId,
        SurfaceId, VertexId,
    },
    math::Point3 as IrPoint3,
    topology::{Body, Coedge, Edge, EdgeCarrier, Face, Loop, LoopBoundary, Region, Sense, Shell},
    transform::Transform,
};
use cadmpeg_tessellate::{Options, Tessellator};

use super::{
    CadImportOptions,
    subset::{
        add, apply_transform, cross, dot, push_tri, scale, sub, tessellate_subset_surface, unit_vec,
    },
};
use crate::tessellation::triangulate_contours_2d;

const MAX_VERTICES_PER_FACE: usize = 200_000;

pub(super) struct CadTessContext<'ir> {
    tess: Tessellator<'ir>,
    options: CadImportOptions,
    regions: HashMap<&'ir RegionId, &'ir Region>,
    shells: HashMap<&'ir ShellId, &'ir Shell>,
    faces: HashMap<&'ir FaceId, &'ir Face>,
    loops: HashMap<&'ir LoopId, &'ir Loop>,
    coedges: HashMap<&'ir CoedgeId, &'ir Coedge>,
    edges: HashMap<&'ir EdgeId, &'ir Edge>,
    vertices: HashMap<&'ir VertexId, &'ir PointId>,
    points: HashMap<&'ir PointId, [f64; 3]>,
    surfaces: HashMap<&'ir SurfaceId, &'ir SurfaceGeometry>,
    procedural_surfaces: HashMap<&'ir ProceduralSurfaceId, &'ir ProceduralSurfaceDefinition>,
}

impl<'ir> CadTessContext<'ir> {
    pub(super) fn new(ir: &'ir CadIr, options: CadImportOptions) -> Self {
        let tess_opts = Options {
            chord: options.linear_deflection,
            angle: options.angle_deflection,
            pcurve_tolerance: None,
            max_vertices: MAX_VERTICES_PER_FACE,
        };
        Self {
            tess: Tessellator::new(ir, tess_opts),
            options,
            regions: ir.model.regions.iter().map(|r| (&r.id, r)).collect(),
            shells: ir.model.shells.iter().map(|s| (&s.id, s)).collect(),
            faces: ir.model.faces.iter().map(|f| (&f.id, f)).collect(),
            loops: ir.model.loops.iter().map(|l| (&l.id, l)).collect(),
            coedges: ir.model.coedges.iter().map(|c| (&c.id, c)).collect(),
            edges: ir.model.edges.iter().map(|e| (&e.id, e)).collect(),
            vertices: ir
                .model
                .vertices
                .iter()
                .map(|v| (&v.id, &v.point))
                .collect(),
            points: ir
                .model
                .points
                .iter()
                .map(|p| (&p.id, p.position().get().into()))
                .collect(),
            surfaces: ir
                .model
                .surfaces
                .iter()
                .map(|s| (&s.id, &s.geometry))
                .collect(),
            procedural_surfaces: ir
                .model
                .procedural_surfaces
                .iter()
                .map(|p| (&p.id, p.definition()))
                .collect(),
        }
    }

    pub(super) fn body_shells(&self, body: &'ir Body) -> Vec<&'ir Shell> {
        body.regions
            .iter()
            .filter_map(|rid| self.regions.get(rid))
            .flat_map(|region| &region.shells)
            .filter_map(|sid| self.shells.get(sid).copied())
            .collect()
    }

    pub(super) fn tessellate_shell(
        &mut self,
        shell: &Shell,
        transform: Transform,
        out: &mut Vec<[[f64; 3]; 3]>,
    ) {
        let invert_winding = transform.orientation().is_some_and(|det| det < 0.0);
        for fid in shell.faces() {
            self.tessellate_face(fid, transform, invert_winding, out);
        }
    }

    fn tessellate_face(
        &mut self,
        fid: &FaceId,
        transform: Transform,
        invert_winding: bool,
        out: &mut Vec<[[f64; 3]; 3]>,
    ) {
        if let Some(face) = self.faces.get(fid).copied()
            && self.try_planar_free_poly_loop(face, transform, invert_winding, out)
        {
            return;
        }
        if let Ok(mesh) = self.tess.face(fid) {
            for [i0, i1, i2] in mesh.triangles {
                let p0 = apply_transform(transform, mesh.positions[i0]);
                let p1 = apply_transform(transform, mesh.positions[i1]);
                let p2 = apply_transform(transform, mesh.positions[i2]);
                push_tri(out, p0, p1, p2, invert_winding);
            }
            return;
        }
        if let Some(face) = self.faces.get(fid).copied()
            && let Some(surface) = self.surfaces.get(&face.surface).copied()
        {
            tessellate_subset_surface(
                face,
                surface,
                &self.procedural_surfaces,
                &self.surfaces,
                self.options,
                transform,
                invert_winding,
                out,
            );
        }
    }

    /// Fast-path for `FACETED_BREP` / `POLY_LOOP` faces whose edges are
    /// `EdgeCarrier::Free` segments lying on a `PlaneSurface`.
    fn try_planar_free_poly_loop(
        &self,
        face: &Face,
        transform: Transform,
        invert_winding: bool,
        out: &mut Vec<[[f64; 3]; 3]>,
    ) -> bool {
        let Some(SurfaceGeometry::Solved(SolvedSurfaceGeometry::Plane(plane))) =
            self.surfaces.get(&face.surface).copied()
        else {
            return false;
        };
        let loop_ids = face.loops.to_vec();
        if loop_ids.is_empty() {
            return false;
        }
        let mut rings_3d: Vec<Vec<[f64; 3]>> = Vec::with_capacity(loop_ids.len());
        for lid in &loop_ids {
            let Some(pts) = self.free_ring_points(lid) else {
                return false;
            };
            rings_3d.push(pts);
        }

        let normal = unit_vec(plane.frame().axis());
        let expected_normal = match face.sense {
            Sense::Forward => normal,
            Sense::Reversed => [-normal[0], -normal[1], -normal[2]],
        };

        if rings_3d.len() == 1 && rings_3d[0].len() == 3 {
            let [a, b, c] = [rings_3d[0][0], rings_3d[0][1], rings_3d[0][2]];
            let flip = dot(cross(sub(b, a), sub(c, a)), expected_normal) < 0.0;
            let (p0, p1, p2) = if flip { (a, c, b) } else { (a, b, c) };
            push_tri(
                out,
                apply_transform(transform, IrPoint3::from(p0)),
                apply_transform(transform, IrPoint3::from(p1)),
                apply_transform(transform, IrPoint3::from(p2)),
                invert_winding,
            );
            return true;
        }

        let origin: [f64; 3] = plane.origin().get().into();
        let u_axis = unit_vec(plane.frame().reference());
        let v_axis = unit_vec(&plane.frame().binormal());
        let contours_2d: Vec<Vec<[f64; 2]>> = rings_3d
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|&p| {
                        let d = sub(p, origin);
                        [dot(d, u_axis), dot(d, v_axis)]
                    })
                    .collect()
            })
            .collect();
        let tris_2d = triangulate_contours_2d(&contours_2d);
        for chunk in tris_2d.as_chunks::<3>().0 {
            let pts: [[f64; 3]; 3] = std::array::from_fn(|k| {
                let [u, v] = chunk[k];
                add(add(origin, scale(u_axis, u)), scale(v_axis, v))
            });
            let flip = dot(
                cross(sub(pts[1], pts[0]), sub(pts[2], pts[0])),
                expected_normal,
            ) < 0.0;
            let (p0, p1, p2) = if flip {
                (pts[0], pts[2], pts[1])
            } else {
                (pts[0], pts[1], pts[2])
            };
            push_tri(
                out,
                apply_transform(transform, IrPoint3::from(p0)),
                apply_transform(transform, IrPoint3::from(p1)),
                apply_transform(transform, IrPoint3::from(p2)),
                invert_winding,
            );
        }
        true
    }

    fn free_ring_points(&self, lid: &LoopId) -> Option<Vec<[f64; 3]>> {
        let lp = self.loops.get(lid)?;
        let LoopBoundary::Ring(ring) = &lp.boundary else {
            return None;
        };
        let mut pts = Vec::with_capacity(ring.coedges().len());
        for cid in ring.coedges() {
            pts.push(self.free_coedge_start(cid)?);
        }
        (pts.len() >= 3).then_some(pts)
    }

    fn free_coedge_start(&self, cid: &CoedgeId) -> Option<[f64; 3]> {
        let coedge = self.coedges.get(cid)?;
        let edge = self.edges.get(&coedge.edge)?;
        if !matches!(edge.carrier, EdgeCarrier::Free) {
            return None;
        }
        let vid = match coedge.sense {
            Sense::Forward => &edge.start,
            Sense::Reversed => &edge.end,
        };
        let pid = self.vertices.get(vid)?;
        self.points.get(pid).copied()
    }
}
