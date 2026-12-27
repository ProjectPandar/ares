//! Fallback tessellation for loop-less `ProceduralSurfaceDefinition::Subset`
//! (`RECTANGULAR_TRIMMED_SURFACE` in `GEOMETRIC_SET`,
//! `OrcaSlicer/tests/data/surface_model_geometric_set.step`) plus 3D vector helpers.

use std::collections::HashMap;

use cadmpeg_ir::{
    geometry::{ProceduralSurfaceDefinition, SolvedSurfaceGeometry, SurfaceGeometry},
    ids::{ProceduralSurfaceId, SurfaceId},
    math::Point3 as IrPoint3,
    topology::{Face, Sense},
    transform::Transform,
    units::{OrthonormalFrame3, UnitVector3},
};

use super::CadImportOptions;

const MAX_SUBSET_GRID_STEPS: usize = 256;

#[allow(clippy::too_many_arguments)]
pub(super) fn tessellate_subset_surface<'ir>(
    face: &Face,
    surface: &SurfaceGeometry,
    procedural: &HashMap<&'ir ProceduralSurfaceId, &'ir ProceduralSurfaceDefinition>,
    surfaces: &HashMap<&'ir SurfaceId, &'ir SurfaceGeometry>,
    options: CadImportOptions,
    transform: Transform,
    invert_winding: bool,
    out: &mut Vec<[[f64; 3]; 3]>,
) {
    let SurfaceGeometry::Procedural { construction, .. } = surface else {
        return;
    };
    let Some(ProceduralSurfaceDefinition::Subset(subset)) = procedural.get(construction).copied()
    else {
        return;
    };
    let Some(SurfaceGeometry::Solved(support)) = surfaces.get(subset.support()).copied() else {
        return;
    };
    let [u_range, v_range] = subset.parameter_ranges();
    let [u0, u1] = u_range.endpoints();
    let [v0, v1] = v_range.endpoints();
    let flip = (face.sense == Sense::Reversed) ^ invert_winding;

    match support {
        SolvedSurfaceGeometry::Plane(plane) => {
            let origin: [f64; 3] = plane.origin().get().into();
            let frame = plane.frame();
            let corners = [
                eval_plane(origin, frame, u0, v0),
                eval_plane(origin, frame, u1, v0),
                eval_plane(origin, frame, u1, v1),
                eval_plane(origin, frame, u0, v1),
            ]
            .map(|p| apply_transform(transform, IrPoint3::from(p)));
            push_tri(out, corners[0], corners[1], corners[2], flip);
            push_tri(out, corners[0], corners[2], corners[3], flip);
        }
        SolvedSurfaceGeometry::Cylinder(cyl) => {
            let r = cyl.radius().get();
            let nu = angular_steps((u1 - u0).abs(), r, options);
            emit_grid(nu, 1, [u0, u1], [v0, v1], transform, flip, out, |u, v| {
                let o: [f64; 3] = cyl.origin().get().into();
                let ax = unit_vec(cyl.frame().axis());
                let rx = unit_vec(cyl.frame().reference());
                let ry = unit_vec(&cyl.frame().binormal());
                let radial = add(scale(rx, r * u.cos()), scale(ry, r * u.sin()));
                add(add(o, radial), scale(ax, v))
            });
        }
        SolvedSurfaceGeometry::Cone(cone) => {
            let o: [f64; 3] = cone.origin().get().into();
            let ax = unit_vec(cone.frame().axis());
            let rx = unit_vec(cone.frame().reference());
            let ry = unit_vec(&cone.frame().binormal());
            let r0 = cone.radius().get();
            let ratio = cone.ratio().get();
            let slope = cone.half_angle().get().tan();
            let max_r = (r0 + v0 * slope).abs().max((r0 + v1 * slope).abs()) * ratio.max(1.0);
            let nu = angular_steps((u1 - u0).abs(), max_r, options);
            emit_grid(nu, 1, [u0, u1], [v0, v1], transform, flip, out, |u, v| {
                let local_r = r0 + v * slope;
                let radial = add(
                    scale(rx, local_r * u.cos()),
                    scale(ry, local_r * ratio * u.sin()),
                );
                add(add(o, radial), scale(ax, v))
            });
        }
        SolvedSurfaceGeometry::Sphere(sph) => {
            let r = sph.radius().get().abs();
            let nu = angular_steps((u1 - u0).abs(), r, options);
            let nv = angular_steps((v1 - v0).abs(), r, options);
            emit_grid(nu, nv, [u0, u1], [v0, v1], transform, flip, out, |u, v| {
                let c: [f64; 3] = sph.center().get().into();
                let ax = unit_vec(sph.frame().axis());
                let rx = unit_vec(sph.frame().reference());
                let ry = unit_vec(&sph.frame().binormal());
                let cv = v.cos();
                add(
                    add(c, scale(rx, r * cv * u.cos())),
                    add(scale(ry, r * cv * u.sin()), scale(ax, r * v.sin())),
                )
            });
        }
        SolvedSurfaceGeometry::Torus(torus) => {
            let c: [f64; 3] = torus.center().get().into();
            let ax = unit_vec(torus.frame().axis());
            let rx = unit_vec(torus.frame().reference());
            let ry = unit_vec(&torus.frame().binormal());
            let major = torus.major_radius().get();
            let minor = torus.minor_radius().get();
            let nu = angular_steps((u1 - u0).abs(), major + minor.abs(), options);
            let nv = angular_steps((v1 - v0).abs(), minor.abs(), options);
            emit_grid(nu, nv, [u0, u1], [v0, v1], transform, flip, out, |u, v| {
                let ring = major + minor * v.cos();
                add(
                    add(c, scale(rx, ring * u.cos())),
                    add(scale(ry, ring * u.sin()), scale(ax, minor * v.sin())),
                )
            });
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_grid(
    nu: usize,
    nv: usize,
    [u0, u1]: [f64; 2],
    [v0, v1]: [f64; 2],
    transform: Transform,
    flip: bool,
    out: &mut Vec<[[f64; 3]; 3]>,
    eval: impl Fn(f64, f64) -> [f64; 3],
) {
    let mut grid = Vec::with_capacity((nu + 1) * (nv + 1));
    for iv in 0..=nv {
        let v = v0 + (v1 - v0) * (iv as f64 / nv as f64);
        for iu in 0..=nu {
            let u = u0 + (u1 - u0) * (iu as f64 / nu as f64);
            grid.push(apply_transform(transform, IrPoint3::from(eval(u, v))));
        }
    }
    let stride = nu + 1;
    for iv in 0..nv {
        for iu in 0..nu {
            let a = grid[iv * stride + iu];
            let b = grid[iv * stride + iu + 1];
            let c = grid[(iv + 1) * stride + iu + 1];
            let d = grid[(iv + 1) * stride + iu];
            push_tri(out, a, b, c, flip);
            push_tri(out, a, c, d, flip);
        }
    }
}

fn angular_steps(span: f64, radius: f64, opts: CadImportOptions) -> usize {
    let by_angle = (span / opts.angle_deflection).ceil();
    let chord_angle = if radius > opts.linear_deflection {
        2.0 * (1.0 - opts.linear_deflection / radius).acos()
    } else {
        opts.angle_deflection
    };
    let by_chord = if chord_angle > 1e-6 {
        (span / chord_angle).ceil()
    } else {
        MAX_SUBSET_GRID_STEPS as f64
    };
    (by_angle.max(by_chord) as usize).clamp(1, MAX_SUBSET_GRID_STEPS)
}

fn eval_plane(o: [f64; 3], frame: &OrthonormalFrame3, u: f64, v: f64) -> [f64; 3] {
    let rx = unit_vec(frame.reference());
    let ry = unit_vec(&frame.binormal());
    add(add(o, scale(rx, u)), scale(ry, v))
}

pub(super) fn unit_vec(v: &UnitVector3) -> [f64; 3] {
    let raw = v.as_raw();
    [raw.x, raw.y, raw.z]
}

pub(super) fn apply_transform(transform: Transform, point: IrPoint3) -> [f64; 3] {
    transform
        .apply_point(point)
        .map(|p| p.get().into())
        .unwrap_or_else(|| point.into())
}

pub(super) fn push_tri(
    out: &mut Vec<[[f64; 3]; 3]>,
    p0: [f64; 3],
    p1: [f64; 3],
    p2: [f64; 3],
    invert: bool,
) {
    if !(is_finite_pt(p0) && is_finite_pt(p1) && is_finite_pt(p2)) {
        return;
    }
    let tri = if invert { [p0, p2, p1] } else { [p0, p1, p2] };
    let area2 = cross(sub(tri[1], tri[0]), sub(tri[2], tri[0]));
    if dot(area2, area2) > 0.0 {
        out.push(tri);
    }
}

fn is_finite_pt(p: [f64; 3]) -> bool {
    p[0].is_finite() && p[1].is_finite() && p[2].is_finite()
}

pub(super) fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(super) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub(super) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
