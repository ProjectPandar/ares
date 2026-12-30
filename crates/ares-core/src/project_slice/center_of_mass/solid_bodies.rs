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
use crate::mesh_slicer::slice_mesh_ex;
use crate::parallel::par_range_map_try;
use crate::{CancelToken, Point3d, SliceError, Transform3d};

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

fn geometry_error(_: crate::geometry::ClipperError) -> SliceError {
    SliceError::InvalidInput(
        "center of mass geometry is outside the supported Clipper range".to_owned(),
    )
}

fn slice_slabs(
    mesh: MeshInPlace<'_>,
    zs: &[f32],
    cancel: &CancelToken,
) -> Result<Vec<Vec<ExPolygon>>, SliceError> {
    slice_mesh_ex(
        (mesh.vertices, mesh.triangles),
        zs,
        (mesh.transform, CoordinateScale::Normal),
        cancel,
    )
}

fn union_all(parts: &[&[ExPolygon]]) -> Result<Vec<ExPolygon>, SliceError> {
    let count = parts
        .iter()
        .map(|part| {
            part.iter()
                .map(|region| 1 + region.holes().len())
                .sum::<usize>()
        })
        .sum();
    let mut polygons = Vec::with_capacity(count);
    for part in parts {
        for region in *part {
            polygons.push(region.contour().clone());
            polygons.extend(region.holes().iter().cloned());
        }
    }
    union_ex(&polygons, FillRule::NonZero).map_err(geometry_error)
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
            density * thickness * (area.area * z),
        ],
        second: std::array::from_fn(|row| {
            std::array::from_fn(|column| density * thickness * second[row][column])
        }),
    };
    moments.add(&weighted);
}

fn weighted_moments(
    slices: &[&[ExPolygon]],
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
        let printed = difference_ex(slices[i], &later).map_err(geometry_error)?;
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
        later = union_expolygons(&later, slices[i]).map_err(geometry_error)?;
    }
    Ok(moments)
}

fn slab_moments(
    slices: &[Vec<Vec<ExPolygon>>],
    densities: &[f64],
    (cut, k): (&[ExPolygon], usize),
    (thickness, z, uniform): (f64, f64, bool),
) -> Result<(Vec<ExPolygon>, Vec<Moments>), SliceError> {
    let parts: Vec<&[ExPolygon]> = slices.iter().map(|solid| solid[k].as_slice()).collect();
    let all = union_all(&parts)?;
    let islands = difference_ex(&all, cut).map_err(geometry_error)?;
    let mut moments = vec![Moments::default(); islands.len()];
    if uniform {
        let density = densities.first().copied().unwrap_or(1.0);
        for (island, region) in islands.iter().enumerate() {
            add_island_moments(&mut moments[island], region, density, thickness, z);
        }
    } else {
        moments = weighted_moments(&parts, densities, (cut, &islands), (thickness, z))?;
    }
    Ok((islands, moments))
}

fn body_from_moments(sum: &Moments, outline: &[Point], z_min: f64, z_max: f64) -> SolidBody {
    if sum.mass <= 0.0 {
        return SolidBody {
            mass: 0.0,
            volume: 0.0,
            center: [0.0; 3],
            spread: [[0.0; 3]; 3],
            hull: Vec::new(),
            z_min,
            z_max,
        };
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
    SolidBody {
        mass: sum.mass,
        volume: sum.volume,
        center,
        spread,
        hull: convex_hull(outline),
        z_min,
        z_max,
    }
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
    let cancel = CancelToken::new();
    let slices = par_range_map_try(solids.len(), &cancel, |index| {
        slice_slabs(solids[index], &zs, &cancel)
    })?;
    let negative_slices = par_range_map_try(negatives.len(), &cancel, |index| {
        slice_slabs(negatives[index], &zs, &cancel)
    })?;
    let mut cut = vec![Vec::<ExPolygon>::new(); slabs];
    for sliced in negative_slices {
        for (k, mut layer) in sliced.into_iter().enumerate() {
            cut[k].append(&mut layer);
        }
    }
    let uniform = densities.windows(2).all(|pair| pair[0] == pair[1]);
    let slab_results = par_range_map_try(slabs, &cancel, |k| {
        slab_moments(
            &slices,
            densities,
            (&cut[k], k),
            (thickness, f64::from(zs[k]), uniform),
        )
    })?;
    let mut islands = Vec::with_capacity(slabs);
    let mut moments = Vec::with_capacity(slabs);
    for (layer, layer_moments) in slab_results {
        islands.push(layer);
        moments.push(layer_moments);
    }
    let layers: Vec<&[ExPolygon]> = islands.iter().map(Vec::as_slice).collect();
    let (bodies, count) = connected_bodies(&layers)?;
    let mut sums = vec![Moments::default(); count];
    let mut outlines = vec![Vec::<Point>::new(); count];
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
    Ok((0..count)
        .map(|body| body_from_moments(&sums[body], &outlines[body], z_mins[body], z_maxs[body]))
        .collect())
}
