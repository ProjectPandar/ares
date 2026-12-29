//! `GCode.cpp::set_mass_locator` (`GCode.cpp:2716-2871`) and the
//! `ConnectedBodies.cpp` island / body locator.

mod bodies;
mod island;

use crate::gcode_processor::{MassLocation, ObjectMass};
use crate::geometry::{BoundingBox, CoordinateScale, ExPolygon, Point};
use crate::project_slice::centering;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::{ProjectObject, ProjectVolumeType};

use bodies::connected_bodies;
use island::IslandLocator;

const Z_TOLERANCE: f64 = 0.002;

struct Layer<'a> {
    z: f64,
    islands: IslandLocator<'a>,
}

struct Object<'a> {
    layers: Vec<Layer<'a>>,
    bodies_count: usize,
    first_body: i32,
    first_instance: i32,
    instances_len: usize,
    bodies: Vec<Vec<usize>>,
}

#[derive(Clone, Copy)]
pub(super) struct Hit {
    object: usize,
    instance: usize,
    layer: usize,
    island: usize,
}

struct Instance {
    shift: Point,
    footprint: BoundingBox,
    crowded: bool,
    name: String,
    model_instance: i32,
    assembly: bool,
}

pub(super) struct Locator<'a> {
    objects: Vec<Object<'a>>,
    instances: Vec<Instance>,
    scale: CoordinateScale,
}

fn merge_bounds(bounds: &mut Option<BoundingBox>, other: BoundingBox) {
    *bounds = Some(match bounds {
        Some(current) => BoundingBox::new(
            Point::new(
                current.min().x().min(other.min().x()),
                current.min().y().min(other.min().y()),
            ),
            Point::new(
                current.max().x().max(other.max().x()),
                current.max().y().max(other.max().y()),
            ),
        ),
        None => other,
    });
}

fn assembly(object: &ProjectObject) -> bool {
    let parts = object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .count();
    parts > 1
        || object
            .volumes()
            .iter()
            .any(|volume| volume.volume_type() == ProjectVolumeType::NegativeVolume)
}

impl<'a> Locator<'a> {
    pub(super) fn new(traversal: &'a PreparedPostClassicTraversal) -> Self {
        let scale = traversal.scale;
        let margin = scale.checked_scale(1.0).unwrap_or(0);
        let mut objects = Vec::new();
        let mut instances = Vec::new();
        let mut bodies_total = 0i32;
        for (object_index, print_object) in traversal.objects.iter().enumerate() {
            let physical_layers = print_object.physical_layers();
            if physical_layers.is_empty() {
                continue;
            }
            let (resolved, group) = traversal.print_object_config(object_index);
            let model = &traversal.project.objects()[resolved.source_object_index];
            let assembly = assembly(model);
            let slices: Vec<&[ExPolygon]> = (0..physical_layers.len())
                .map(|index| print_object.slices(index).unwrap_or_default())
                .collect();
            let (bodies_count, bodies) = if assembly {
                match connected_bodies(&slices) {
                    Ok((bodies, count)) if count >= 2 => (count, bodies),
                    Ok(_) => (0, vec![Vec::new(); physical_layers.len()]),
                    Err(_) => (0, vec![Vec::new(); physical_layers.len()]),
                }
            } else {
                (0, vec![Vec::new(); physical_layers.len()])
            };
            let mut layers = Vec::with_capacity(physical_layers.len());
            let mut bounds: Option<BoundingBox> = None;
            for (index, layer) in physical_layers.iter().enumerate() {
                let islands = IslandLocator::new(slices[index], margin, bodies_count > 0);
                for &island_box in islands.boxes() {
                    merge_bounds(&mut bounds, island_box);
                }
                layers.push(Layer {
                    z: layer.print_z,
                    islands,
                });
            }
            let base_box =
                bounds.unwrap_or_else(|| BoundingBox::new(Point::new(0, 0), Point::new(0, 0)));
            let center = centering::center(model, group, scale)
                .expect("sliced object retains its raw center");
            let first_instance = instances.len() as i32;
            let first_body = bodies_total;
            for (local, &member) in group.instance_indices.iter().enumerate() {
                let instance = &model.instances()[member];
                let shift = super::footprint::instance_shift(instance, center, scale);
                let footprint = BoundingBox::new(
                    Point::new(
                        base_box.min().x() + shift.x(),
                        base_box.min().y() + shift.y(),
                    ),
                    Point::new(
                        base_box.max().x() + shift.x(),
                        base_box.max().y() + shift.y(),
                    ),
                );
                let _ = local;
                instances.push(Instance {
                    shift,
                    footprint,
                    crowded: false,
                    name: model.name().to_owned(),
                    model_instance: member as i32,
                    assembly,
                });
            }
            bodies_total += (bodies_count * group.instance_indices.len()) as i32;
            objects.push(Object {
                layers,
                bodies_count,
                first_body,
                first_instance,
                instances_len: group.instance_indices.len(),
                bodies,
            });
        }
        for index in 0..instances.len() {
            let footprint = instances[index].footprint;
            instances[index].crowded = (0..instances.len())
                .any(|other| other != index && footprint.overlap(instances[other].footprint));
        }
        Self {
            objects,
            instances,
            scale,
        }
    }

    pub(super) fn masses(&self) -> Vec<ObjectMass> {
        self.instances
            .iter()
            .map(|instance| ObjectMass {
                assembly: instance.assembly,
                name: instance.name.clone(),
                instance: instance.model_instance,
                ..Default::default()
            })
            .collect()
    }

    fn location(&self, hit: Hit, last: &mut Option<Hit>) -> MassLocation {
        *last = Some(hit);
        let object = &self.objects[hit.object];
        let body = if object.bodies_count == 0 {
            -1
        } else {
            object.first_body
                + (hit.instance * object.bodies_count + object.bodies[hit.layer][hit.island]) as i32
        };
        MassLocation {
            object: object.first_instance + hit.instance as i32,
            body,
        }
    }

    pub(super) fn locate(
        &self,
        point: [f64; 3],
        support: bool,
        last: &mut Option<Hit>,
    ) -> MassLocation {
        let Some(x) = self.scale.checked_scale(point[0]) else {
            return MassLocation::default();
        };
        let Some(y) = self.scale.checked_scale(point[1]) else {
            return MassLocation::default();
        };
        let point_2d = Point::new(x, y);
        if support {
            let mut found = -1;
            let mut inside = false;
            let mut best = f64::MAX;
            for (index, instance) in self.instances.iter().enumerate() {
                let box_ = instance.footprint;
                let dx = (box_.min().x() - point_2d.x()).max(0);
                let dy = (box_.min().y() - point_2d.y()).max(0);
                let ex = (point_2d.x() - box_.max().x()).max(0);
                let ey = (point_2d.y() - box_.max().y()).max(0);
                let gap = (dx.max(ex) as f64).powi(2) + (dy.max(ey) as f64).powi(2);
                let in_box = gap == 0.0;
                let centre = box_.center();
                let distance = if in_box {
                    let cx = (centre.x() - point_2d.x()) as f64;
                    let cy = (centre.y() - point_2d.y()) as f64;
                    cx * cx + cy * cy
                } else {
                    gap
                };
                if (in_box && !inside) || (in_box == inside && distance < best) {
                    found = index as i32;
                    inside = in_box;
                    best = distance;
                }
            }
            return MassLocation {
                object: found,
                body: -1,
            };
        }
        let z = point[2] - Z_TOLERANCE;
        let local = |object: &Object<'_>, instance: usize| {
            let instance = &self.instances[object.first_instance as usize + instance];
            Point::new(
                point_2d.x() - instance.shift.x(),
                point_2d.y() - instance.shift.y(),
            )
        };
        if let Some(previous) = *last {
            let object = &self.objects[previous.object];
            if !(object.layers[previous.layer].z < z)
                && (previous.layer == 0 || object.layers[previous.layer - 1].z < z)
                && object.layers[previous.layer].islands.holds(
                    previous.island,
                    local(object, previous.instance),
                    self.instances[object.first_instance as usize + previous.instance].crowded,
                )
            {
                return self.location(previous, last);
            }
        }
        let mut nearest = None;
        let mut distance = f64::MAX;
        for (object_index, object) in self.objects.iter().enumerate() {
            let above = object.layers.partition_point(|layer| layer.z < z);
            if above == object.layers.len() {
                continue;
            }
            for instance in 0..object.instances_len {
                let crowded = self.instances[object.first_instance as usize + instance].crowded;
                let (island, gap) = object.layers[above]
                    .islands
                    .find(local(object, instance), crowded);
                if island < 0 {
                    continue;
                }
                let hit = Hit {
                    object: object_index,
                    instance,
                    layer: above,
                    island: island as usize,
                };
                if gap == 0.0 || !crowded {
                    return self.location(hit, last);
                }
                if gap < distance {
                    distance = gap;
                    nearest = Some(hit);
                }
            }
        }
        nearest.map_or_else(MassLocation::default, |hit| self.location(hit, last))
    }
}
