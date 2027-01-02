//! Distance of an emboss volume from the surface of the object's other parts
//! (`SurfaceDrag.cpp:198-257`) and its local Z move (`do_local_z_move`).

use crate::Point3d;
use crate::geometry::ray_triangle::{Vec3, intersect_triangle};
use crate::project::{Project, ProjectVolumeType, Transform3d};

fn transform_direction(transform: Transform3d, direction: [f64; 3]) -> [f64; 3] {
    let matrix = transform.as_matrix();
    [0, 1, 2].map(|row| {
        matrix[row][0] * direction[0]
            + matrix[row][1] * direction[1]
            + matrix[row][2] * direction[2]
    })
}

fn world_bbox_size_z(project: &Project, object: usize, volume: usize, world: Transform3d) -> f64 {
    let mesh = project.objects()[object].volumes()[volume].mesh();
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for vertex in mesh.vertices() {
        let z = world.transform_point(*vertex).z;
        min = min.min(z);
        max = max.max(z);
    }
    (max - min).max(0.0)
}

struct Raycaster<'a> {
    project: &'a Project,
    object: usize,
    volume: usize,
    instance: Transform3d,
}

fn triangle_hit(
    world: Transform3d,
    origin: [f64; 3],
    direction: [f64; 3],
    corners: [[f64; 3]; 3],
) -> Option<(f64, Point3d)> {
    let t = intersect_triangle(origin, direction, corners, 1e-12)?;
    let local_hit = [
        origin[0] + direction[0] * t,
        origin[1] + direction[1] * t,
        origin[2] + direction[2] * t,
    ];
    let distance = (local_hit[0] - origin[0]).powi(2)
        + (local_hit[1] - origin[1]).powi(2)
        + (local_hit[2] - origin[2]).powi(2);
    let hit = world.transform_point(Point3d::new(local_hit[0], local_hit[1], local_hit[2]));
    Some((distance, hit))
}

fn triangle_corners(triangle: &[u32; 3], vertices: &[Point3d]) -> [[f64; 3]; 3] {
    triangle.map(|vertex| {
        let point = vertices[vertex as usize];
        [point.x, point.y, point.z]
    })
}

impl Raycaster<'_> {
    fn closest_in_part(
        &self,
        part: &crate::project::ProjectVolume,
        point: Point3d,
        direction: [f64; 3],
        closest: &mut Option<(f64, Point3d)>,
    ) {
        let world = self.instance.then(part.transform());
        let Some(inverse) = world.try_inverse_affine() else {
            return;
        };
        let local_point = inverse.transform_point(point);
        let local_direction = transform_direction(inverse, direction);
        let mesh = part.mesh();
        let vertices = mesh.vertices();
        let origin = [local_point.x, local_point.y, local_point.z];
        for triangle in mesh.triangles() {
            let corners = triangle_corners(triangle, vertices);
            let Some((distance, hit)) = triangle_hit(world, origin, local_direction, corners)
            else {
                continue;
            };
            if closest
                .as_ref()
                .is_some_and(|(previous, _)| *previous < distance)
            {
                continue;
            }
            *closest = Some((distance, hit));
        }
    }

    fn closest_hit(&self, point: Point3d, direction: [f64; 3]) -> Option<Point3d> {
        let item = self.project.objects().get(self.object)?;
        let mut closest: Option<(f64, Point3d)> = None;
        for (index, part) in item.volumes().iter().enumerate() {
            if index == self.volume || part.volume_type() != ProjectVolumeType::ModelPart {
                continue;
            }
            self.closest_in_part(part, point, direction, &mut closest);
        }
        closest.map(|(_, hit)| hit)
    }
}

/// `calc_distance` (`SurfaceDrag.cpp:223-257`): signed distance of the volume center to the
/// nearest surface of the object's other solid parts along its local Z, `None` within
/// `1e-2` or beyond `2 * height` from it.
pub(super) fn distance_to_surface(project: &Project, object: usize, volume: usize) -> Option<f32> {
    let item = project.objects().get(object)?;
    let target = item.volumes().get(volume)?;
    let instance = item.instances().first()?.transform();
    let mut world = instance.then(target.transform());
    if let Some(fix) = target.emboss_shape().and_then(|shape| shape.fix_3mf_tr)
        && let Some(inverse) = fix.try_inverse_affine()
    {
        world = world.then(inverse);
    }
    let point = world.transform_point(Point3d::new(0.0, 0.0, 0.0));
    let matrix = world.as_matrix();
    let direction = [-matrix[0][2], -matrix[1][2], -matrix[2][2]];
    if !direction.iter().all(|value| value.is_finite()) || direction == [0.0; 3] {
        return None;
    }
    let height = world_bbox_size_z(project, object, volume, world);
    let max_squared = (2.0 * height).powi(2).max(10.0);
    let raycaster = Raycaster {
        project,
        object,
        volume,
        instance,
    };
    let hit = raycaster.closest_hit(point, direction)?;
    let diff: Vec3 = [hit.x - point.x, hit.y - point.y, hit.z - point.z];
    let distance_squared = diff[0] * diff[0] + diff[1] * diff[1] + diff[2] * diff[2];
    if distance_squared > max_squared || distance_squared < 1e-4 {
        return None;
    }
    let dot = diff[0] * direction[0] + diff[1] * direction[1] + diff[2] * direction[2];
    let sign = if dot > 0.0 { 1.0 } else { -1.0 };
    Some((sign * distance_squared.sqrt()) as f32)
}

/// Moves one volume along its local Z (`Selection::translate(..., Local)`).
pub(super) fn move_local_z(project: &mut Project, object: usize, volume: usize, delta: f64) {
    if delta == 0.0 {
        return;
    }
    let transform = project.objects()[object].volumes()[volume]
        .transform()
        .translated(Point3d::new(0.0, 0.0, delta));
    project.set_volume_transform(object, volume, transform);
}
