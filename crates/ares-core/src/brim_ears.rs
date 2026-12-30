//! Brim Ears editing (`GLGizmoBrimEars.cpp` at v2.5.0).
//! See `docs/architecture/2026-12-28-brim-ears-tool.md`.

mod auto;
mod default_radius;
mod edit;
mod geometry;
mod session;
mod state;

pub use crate::BrimPoint;
pub use auto::{BrimEarsAutoGenerate, auto_generate};
pub use state::{BrimEarEntry, BrimEarsView};
pub(crate) use state::{BrimEarsEdit, BrimEarsPrefs};

use crate::geometry::{ExPolygon, Point, Polygon};
use crate::{ProjectVolumeType, SliceError, Transform3d};

/// One scaled-coordinate expolygon (`coord_t` lattice units).
#[derive(Clone, Debug, PartialEq)]
pub struct BrimEarExPolygon {
    pub contour: Vec<[i64; 2]>,
    pub holes: Vec<Vec<[i64; 2]>>,
}

impl BrimEarExPolygon {
    fn from_geometry(polygon: &ExPolygon) -> Self {
        Self {
            contour: points_out(polygon.contour().points()),
            holes: polygon
                .holes()
                .iter()
                .map(|hole| points_out(hole.points()))
                .collect(),
        }
    }

    fn into_geometry(self) -> ExPolygon {
        ExPolygon::new(
            Polygon::new(points_in(&self.contour)),
            self.holes
                .iter()
                .map(|hole| Polygon::new(points_in(hole)))
                .collect(),
        )
    }
}

fn points_out(points: &[Point]) -> Vec<[i64; 2]> {
    points.iter().map(|point| [point.x(), point.y()]).collect()
}

fn points_in(points: &[[i64; 2]]) -> Vec<Point> {
    points
        .iter()
        .map(|point| Point::new(point[0], point[1]))
        .collect()
}

/// One input mesh volume for the first-layer slice.
pub struct BrimEarsVolume<'a> {
    pub volume_type: ProjectVolumeType,
    pub vertices: &'a [[f32; 3]],
    pub indices: &'a [[u32; 3]],
    pub instance_transform: [[f64; 4]; 4],
    pub volume_transform: [[f64; 4]; 4],
}

fn transform(rows: [[f64; 4]; 4]) -> Transform3d {
    Transform3d::from_rows(rows)
}

/// `GLGizmoBrimEars::first_layer_slicer` geometry: world-z 0.1 mm slice of
/// model parts minus negative volumes, without the planner centering transform.
pub fn first_layer(volumes: &[BrimEarsVolume<'_>]) -> Result<Vec<BrimEarExPolygon>, SliceError> {
    let slices = volumes
        .iter()
        .map(|volume| geometry::VolumeSlice {
            volume_type: volume.volume_type,
            vertices: volume.vertices,
            indices: volume.indices,
            instance: transform(volume.instance_transform),
            volume: transform(volume.volume_transform),
        })
        .collect::<Vec<_>>();
    Ok(geometry::first_layer(&slices)?
        .iter()
        .map(BrimEarExPolygon::from_geometry)
        .collect())
}

/// `GLGizmoBrimEars::get_detection_radius_max`: 100 mm clamp over contours.
pub fn detection_radius_max(first_layer: &[BrimEarExPolygon]) -> f64 {
    let polygons = first_layer
        .iter()
        .cloned()
        .map(BrimEarExPolygon::into_geometry)
        .collect::<Vec<_>>();
    geometry::detection_radius_max(&polygons)
}

/// `GLGizmoBrimEars::make_polygon`: transformed rounded 24-gon.
pub fn make_polygon(point: BrimPoint, instance_transform: [[f64; 4]; 4]) -> BrimEarExPolygon {
    let polygon = geometry::make_polygon(point, transform(instance_transform));
    BrimEarExPolygon::from_geometry(&polygon)
}

/// `GLGizmoBrimEars::find_single`: per-entry invalid flags.
pub fn find_single(
    points: &[BrimPoint],
    first_layer: &[BrimEarExPolygon],
    instance_transform: [[f64; 4]; 4],
) -> Result<Vec<bool>, SliceError> {
    let polygons = first_layer
        .iter()
        .cloned()
        .map(BrimEarExPolygon::into_geometry)
        .collect::<Vec<_>>();
    geometry::find_single(points, &polygons, transform(instance_transform))
}

/// `GLGizmoBrimEars::generate_points`: simplify and collect ear candidates.
pub fn generate_points(
    polygon: &mut Vec<[i64; 2]>,
    detection_radius: f32,
    max_angle: f32,
    is_outer: bool,
) -> Vec<[i64; 2]> {
    let mut value = Polygon::new(points_in(polygon));
    let ears = geometry::generate_points(&mut value, detection_radius, max_angle, is_outer);
    *polygon = points_out(value.points());
    points_out(&ears)
}
