//! `SolidBody`, `AreaMoments`, `Moments` and `solid_bodies`
//! (`ConnectedBodies.cpp:161-340`).

use super::connected_bodies::connected_bodies;
use super::island::IslandLocator;
use super::mass_properties::MassProperties;
use crate::gcode_processor::MassBox;
use crate::geometry::{
    CoordinateScale, ExPolygon, FillRule, Point, Polygon, convex_hull, difference_ex, union_ex,
    union_expolygons,
};
use crate::mesh_slicer::{
    chain_lines_by_triangle_connectivity, coplanar_edges, index_mesh_edges, make_loops,
    slice_mesh_on_planes,
};
use crate::{Point3d, SliceError, Transform3d};

#[derive(Clone, Copy)]
pub struct MeshInPlace<'a> {
    pub vertices: &'a [[f32; 3]],
    pub triangles: &'a [[u32; 3]],
    pub transform: Transform3d,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SolidBody {
    pub mass: f64,
    pub volume: f64,
    pub center: [f64; 3],
    pub spread: [[f64; 3]; 3],
    pub hull: Vec<Point>,
    pub z_min: f64,
    pub z_max: f64,
}

impl SolidBody {
    fn properties(&self) -> MassProperties {
        MassProperties {
            mass: self.mass,
            volume: self.volume,
            center: self.center,
            spread: self.spread,
        }
    }

    pub fn transformed(&self, trafo: Transform3d) -> MassProperties {
        self.properties().transformed(trafo)
    }

    pub fn bounding_box(&self, trafo: Transform3d) -> MassBox {
        let mut bounds = MassBox::default();
        let scale = CoordinateScale::Normal;
        for point in &self.hull {
            let x = scale.unscale(point.x());
            let y = scale.unscale(point.y());
            for z in [self.z_min, self.z_max] {
                let p = trafo.transform_point(Point3d::new(x, y, z));
                bounds.merge_point([p.x, p.y, p.z]);
            }
        }
        bounds
    }
}

#[derive(Default)]
struct AreaMoments {
    area: f64,
    first: [f64; 2],
    second: [f64; 3],
}

impl AreaMoments {
    fn add(&mut self, polygon: &Polygon) {
        let points = polygon.points();
        let Some(&last) = points.last() else {
            return;
        };
        if points.len() < 3 {
            return;
        }
        let scale = CoordinateScale::Normal;
        let mut p1 = [scale.unscale(last.x()), scale.unscale(last.y())];
        for &point in points {
            let p2 = [scale.unscale(point.x()), scale.unscale(point.y())];
            let a = p1[0] * p2[1] - p1[1] * p2[0];
            self.area += a / 2.0;
            self.first[0] += a / 6.0 * (p1[0] + p2[0]);
            self.first[1] += a / 6.0 * (p1[1] + p2[1]);
            self.second[0] += a / 12.0 * (p1[0] * p1[0] + p1[0] * p2[0] + p2[0] * p2[0]);
            self.second[1] += a / 12.0 * (p1[1] * p1[1] + p1[1] * p2[1] + p2[1] * p2[1]);
            self.second[2] +=
                a / 12.0 * (p1[0] * p1[1] + p2[0] * p2[1] + 0.5 * (p1[0] * p2[1] + p2[0] * p1[1]));
            p1 = p2;
        }
    }
}

#[derive(Clone, Default)]
struct Moments {
    mass: f64,
    volume: f64,
    first: [f64; 3],
    second: [[f64; 3]; 3],
}

impl Moments {
    fn add(&mut self, other: &Self) {
        self.mass += other.mass;
        self.volume += other.volume;
        for axis in 0..3 {
            self.first[axis] += other.first[axis];
        }
        for row in 0..3 {
            for column in 0..3 {
                self.second[row][column] += other.second[row][column];
            }
        }
    }
}

fn weighted_moments(
    slices: &[Vec<ExPolygon>],
    densities: &[f64],
    (cut, islands): (&[ExPolygon], &[ExPolygon]),
    (thickness, z): (f64, f64),
) -> Result<Vec<Moments>, SliceError> {
    let locator = IslandLocator::new(islands, 10, true);
    let mut later = cut.to_vec();
    let mut moments = vec![Moments::default(); islands.len()];
    for i in (0..slices.len()).rev() {
        if slices[i].is_empty() {
            continue;
        }
        let printed = difference_ex(&slices[i], &later).map_err(geometry_error)?;
        for region in printed {
            let point = region
                .contour()
                .points()
                .first()
                .copied()
                .unwrap_or(Point::new(0, 0));
            let (island, _) = locator.find(point, false);
            if island >= 0 && (island as usize) < moments.len() {
                add_island_moments(
                    &mut moments[island as usize],
                    &region,
                    densities[i],
                    thickness,
                    z,
                );
            }
        }
        later = union_expolygons(&later, &slices[i]).map_err(geometry_error)?;
    }
    Ok(moments)
}

fn geometry_error(_: crate::geometry::ClipperError) -> SliceError {
    SliceError::InvalidInput(
        "center of mass geometry is outside the supported Clipper range".to_owned(),
    )
}

fn transformed_scaled(
    vertices: &[[f32; 3]],
    transform: Transform3d,
    scale: CoordinateScale,
) -> Vec<[f32; 3]> {
    let slicing = transform.prescaled_xy(scale.factor());
    vertices
        .iter()
        .map(|vertex| {
            slicing.transform_point_f32(Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            ))
        })
        .collect()
}

fn slice_slabs(
    mesh: MeshInPlace<'_>,
    zs: &[f32],
    scale: CoordinateScale,
) -> Result<Vec<Vec<ExPolygon>>, SliceError> {
    let vertices = transformed_scaled(mesh.vertices, mesh.transform, scale);
    let mirrored = mesh.transform.rotation_determinant() < 0.0;
    let triangles: Vec<[u32; 3]> = if mirrored {
        mesh.triangles.iter().map(|&[a, b, c]| [a, c, b]).collect()
    } else {
        mesh.triangles.to_vec()
    };
    let topology = index_mesh_edges(&triangles)?;
    let plane_vertices: Vec<[f64; 3]> = mesh
        .vertices
        .iter()
        .map(|vertex| {
            let p = mesh.transform.transform_point(Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            ));
            [p.x, p.y, p.z]
        })
        .collect();
    let coplanar = coplanar_edges(&plane_vertices, &triangles, &topology, scale.factor());
    let cancel = crate::CancelToken::new();
    let layers = slice_mesh_on_planes(&vertices, &triangles, zs, &topology, &cancel)?;
    let max_gap = (2.0 / scale.factor()) as i64;
    let mut out = Vec::with_capacity(layers.len());
    for lines in layers {
        let loops = make_loops(
            chain_lines_by_triangle_connectivity(lines, &coplanar),
            max_gap,
        );
        out.push(union_ex(loops.polygons(), FillRule::NonZero).map_err(geometry_error)?);
    }
    Ok(out)
}

fn add_island_moments(
    moments: &mut Moments,
    region: &ExPolygon,
    density: f64,
    thickness: f64,
    z: f64,
) {
    let mut area = AreaMoments::default();
    area.add(region.contour());
    for hole in region.holes() {
        area.add(hole);
    }
    if area.area <= 0.0 {
        return;
    }
    let second = [
        [area.second[0], area.second[2], area.first[0] * z],
        [area.second[2], area.second[1], area.first[1] * z],
        [
            area.first[0] * z,
            area.first[1] * z,
            area.area * (z * z + thickness * thickness / 12.0),
        ],
    ];
    let weighted = Moments {
        mass: density * area.area * thickness,
        volume: area.area * thickness,
        first: [
            density * thickness * area.first[0],
            density * thickness * area.first[1],
            density * thickness * area.area * z,
        ],
        second: std::array::from_fn(|row| {
            std::array::from_fn(|column| density * thickness * second[row][column])
        }),
    };
    moments.add(&weighted);
}

fn body_from_moments(
    sum: &Moments,
    outline: &[Point],
    z_min: f64,
    z_max: f64,
) -> Option<SolidBody> {
    if sum.mass <= 0.0 {
        return None;
    }
    let center = [
        sum.first[0] / sum.mass,
        sum.first[1] / sum.mass,
        sum.first[2] / sum.mass,
    ];
    let spread = std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            sum.second[row][column] / sum.mass - center[row] * center[column]
        })
    });
    let hull = convex_hull(outline);
    Some(SolidBody {
        mass: sum.mass,
        volume: sum.volume,
        center,
        spread,
        hull,
        z_min,
        z_max,
    })
}

/// `solid_bodies` (`ConnectedBodies.cpp:214-331`).
pub fn solid_bodies(
    solids: &[MeshInPlace<'_>],
    densities: &[f64],
    negatives: &[MeshInPlace<'_>],
    slabs: usize,
) -> Result<Vec<SolidBody>, SliceError> {
    if solids.len() != densities.len() {
        return Err(SliceError::InvalidInput(
            "solid bodies need one density per solid".to_owned(),
        ));
    }
    let mut z_min = f64::MAX;
    let mut z_max = f64::MIN;
    for solid in solids {
        for &vertex in solid.vertices {
            let p = solid
                .transform
                .transform_point(Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                ))
                .z;
            z_min = z_min.min(p);
            z_max = z_max.max(p);
        }
    }
    if z_min >= z_max || slabs == 0 {
        return Ok(Vec::new());
    }
    let thickness = (z_max - z_min) / slabs as f64;
    let zs: Vec<f32> = (0..slabs)
        .map(|k| (z_min + (k as f64 + 0.5) * thickness) as f32)
        .collect();
    let scale = CoordinateScale::Normal;
    let mut slices = Vec::with_capacity(solids.len());
    for &solid in solids {
        slices.push(slice_slabs(solid, &zs, scale)?);
    }
    let mut cut = vec![Vec::<ExPolygon>::new(); slabs];
    for &negative in negatives {
        let sliced = slice_slabs(negative, &zs, scale)?;
        for (index, mut layer) in sliced.into_iter().enumerate() {
            cut[index].append(&mut layer);
        }
    }
    let uniform = densities.windows(2).all(|pair| pair[0] == pair[1]);
    let mut islands = vec![Vec::<ExPolygon>::new(); slabs];
    let mut moments = vec![Vec::<Moments>::new(); slabs];
    for k in 0..slabs {
        let mut all = Vec::new();
        for solid in &slices {
            if !solid[k].is_empty() {
                all = union_expolygons(&all, &solid[k]).map_err(geometry_error)?;
            }
        }
        islands[k] = difference_ex(&all, &cut[k]).map_err(geometry_error)?;
        moments[k] = vec![Moments::default(); islands[k].len()];
        let z = f64::from(zs[k]);
        if uniform {
            let density = densities.first().copied().unwrap_or(1.0);
            for (island, region) in islands[k].iter().enumerate() {
                add_island_moments(&mut moments[k][island], region, density, thickness, z);
            }
        } else {
            let slab_slices: Vec<Vec<ExPolygon>> =
                slices.iter().map(|solid| solid[k].clone()).collect();
            moments[k] = weighted_moments(
                &slab_slices,
                densities,
                (&cut[k], &islands[k]),
                (thickness, z),
            )?;
        }
    }
    let layers: Vec<&[ExPolygon]> = islands.iter().map(Vec::as_slice).collect();
    let (bodies, count) = connected_bodies(&layers)?;
    let mut sums = vec![Moments::default(); count];
    let mut outlines = vec![Vec::<Point>::new(); count];
    let mut out: Vec<Option<SolidBody>> = (0..count).map(|_| None).collect();
    let mut z_mins = vec![f64::MAX; count];
    let mut z_maxs = vec![f64::MIN; count];
    for k in 0..slabs {
        for (island, region) in islands[k].iter().enumerate() {
            let body = bodies[k][island];
            sums[body].add(&moments[k][island]);
            outlines[body].extend_from_slice(region.contour().points());
            z_mins[body] = z_mins[body].min(f64::from(zs[k]) - 0.5 * thickness);
            z_maxs[body] = z_maxs[body].max(f64::from(zs[k]) + 0.5 * thickness);
        }
    }
    for body in 0..count {
        out[body] = body_from_moments(&sums[body], &outlines[body], z_mins[body], z_maxs[body]);
    }
    Ok(out.into_iter().flatten().collect())
}
