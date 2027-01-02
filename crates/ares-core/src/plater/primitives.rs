//! Add Primitive: the object-list shapes and default sizes
//! (`GUI_ObjectList.cpp:2547-2805`), their meshes (`TriangleMesh.cpp`) and
//! cooling orientation (`Orient.cpp:650-739`).

use super::PlaterSession;
use super::auto_orient::orient_for_cooling;
use super::clipboard_grid;
use crate::geometry::triangle_mesh_primitives as mesh;
use crate::{FanDirection, Point3d, ProjectMesh, ProjectVolumeType, SliceError, Transform3d};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrimitiveShape {
    Cube,
    Cylinder,
    Sphere,
    Cone,
    Disc,
    Torus,
}

impl PrimitiveShape {
    pub const ALL: [Self; 6] = [
        Self::Cube,
        Self::Cylinder,
        Self::Sphere,
        Self::Cone,
        Self::Disc,
        Self::Torus,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Cube => "Cube",
            Self::Cylinder => "Cylinder",
            Self::Sphere => "Sphere",
            Self::Cone => "Cone",
            Self::Disc => "Disc",
            Self::Torus => "Torus",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|shape| shape.name() == name)
    }

    /// The number of values `create_mesh` takes for this shape.
    pub fn size_len(self) -> usize {
        match self {
            Self::Cube => 3,
            Self::Cylinder | Self::Cone | Self::Disc | Self::Torus => 2,
            Self::Sphere => 1,
        }
    }

    fn fields(self, side: f64) -> Vec<PrimitiveSizeField> {
        match self {
            Self::Cube => vec![
                PrimitiveSizeField {
                    label: "X",
                    value: side,
                },
                PrimitiveSizeField {
                    label: "Y",
                    value: side,
                },
                PrimitiveSizeField {
                    label: "Z",
                    value: side,
                },
            ],
            Self::Cylinder | Self::Cone => vec![
                PrimitiveSizeField {
                    label: "Diameter",
                    value: side,
                },
                PrimitiveSizeField {
                    label: "Height",
                    value: side,
                },
            ],
            Self::Sphere => vec![PrimitiveSizeField {
                label: "Diameter",
                value: side,
            }],
            Self::Disc => vec![
                PrimitiveSizeField {
                    label: "Diameter",
                    value: side,
                },
                PrimitiveSizeField {
                    label: "Height",
                    value: 0.2,
                },
            ],
            Self::Torus => vec![
                PrimitiveSizeField {
                    label: "Inner diameter",
                    value: 0.75 * side,
                },
                PrimitiveSizeField {
                    label: "Tube diameter",
                    value: 0.25 * side,
                },
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrimitiveSizeField {
    pub label: &'static str,
    pub value: f64,
}

/// The Change Type entries (`GUI_Factories.cpp:918-929`): the five
/// `ModelVolumeType` kinds plus the generic Precise Seam entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PartType {
    ModelPart,
    NegativeVolume,
    ParameterModifier,
    SupportBlocker,
    SupportEnforcer,
    PreciseSeam,
    PreciseSeamCenter,
    PreciseSeamLeft,
    PreciseSeamRight,
    PreciseSeamEnforced,
    PreciseSeamBlocked,
    PreciseSeamNeutral,
}

impl PartType {
    pub fn name(self) -> &'static str {
        match self {
            Self::ModelPart => "ModelPart",
            Self::NegativeVolume => "NegativeVolume",
            Self::ParameterModifier => "ParameterModifier",
            Self::SupportBlocker => "SupportBlocker",
            Self::SupportEnforcer => "SupportEnforcer",
            Self::PreciseSeam => "PreciseSeam",
            Self::PreciseSeamCenter => "PreciseSeamCenter",
            Self::PreciseSeamLeft => "PreciseSeamLeft",
            Self::PreciseSeamRight => "PreciseSeamRight",
            Self::PreciseSeamEnforced => "PreciseSeamEnforced",
            Self::PreciseSeamBlocked => "PreciseSeamBlocked",
            Self::PreciseSeamNeutral => "PreciseSeamNeutral",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "ModelPart" => Self::ModelPart,
            "NegativeVolume" => Self::NegativeVolume,
            "ParameterModifier" => Self::ParameterModifier,
            "SupportBlocker" => Self::SupportBlocker,
            "SupportEnforcer" => Self::SupportEnforcer,
            "PreciseSeam" => Self::PreciseSeam,
            "PreciseSeamCenter" => Self::PreciseSeamCenter,
            "PreciseSeamLeft" => Self::PreciseSeamLeft,
            "PreciseSeamRight" => Self::PreciseSeamRight,
            "PreciseSeamEnforced" => Self::PreciseSeamEnforced,
            "PreciseSeamBlocked" => Self::PreciseSeamBlocked,
            "PreciseSeamNeutral" => Self::PreciseSeamNeutral,
            _ => return None,
        })
    }

    pub(crate) fn project_target(
        self,
    ) -> (
        ProjectVolumeType,
        Option<crate::project::PreciseSeamType>,
        bool,
    ) {
        match self {
            Self::ModelPart => (ProjectVolumeType::ModelPart, None, false),
            Self::NegativeVolume => (ProjectVolumeType::NegativeVolume, None, false),
            Self::ParameterModifier => (ProjectVolumeType::ParameterModifier, None, false),
            Self::SupportBlocker => (ProjectVolumeType::SupportBlocker, None, false),
            Self::SupportEnforcer => (ProjectVolumeType::SupportEnforcer, None, false),
            Self::PreciseSeam => (
                ProjectVolumeType::ParameterModifier,
                Some(crate::project::PreciseSeamType::Center),
                true,
            ),
            Self::PreciseSeamCenter => seam_target(crate::project::PreciseSeamType::Center),
            Self::PreciseSeamLeft => seam_target(crate::project::PreciseSeamType::Left),
            Self::PreciseSeamRight => seam_target(crate::project::PreciseSeamType::Right),
            Self::PreciseSeamEnforced => seam_target(crate::project::PreciseSeamType::Enforced),
            Self::PreciseSeamBlocked => seam_target(crate::project::PreciseSeamType::Blocked),
            Self::PreciseSeamNeutral => seam_target(crate::project::PreciseSeamType::Neutral),
        }
    }
}

fn seam_target(
    seam: crate::project::PreciseSeamType,
) -> (
    ProjectVolumeType,
    Option<crate::project::PreciseSeamType>,
    bool,
) {
    (ProjectVolumeType::ParameterModifier, Some(seam), false)
}

type IndexedMesh = (Vec<[f32; 3]>, Vec<[u32; 3]>);

/// `primitive_angle_step(radius)` (`GUI_ObjectList.cpp:2613-2617`): facets
/// stay within 0.002 mm of the circle, in 16..720 segments.
fn primitive_angle_step(radius: f64) -> f64 {
    let step = 2.0 * f64::acos(1.0 - (0.002_f64 / radius).min(1.0));
    step.clamp(
        2.0 * std::f64::consts::PI / 720.0,
        2.0 * std::f64::consts::PI / 16.0,
    )
}

/// `create_mesh(type_name, size, bb)` (`GUI_ObjectList.cpp:2620-2643`) for
/// the six generic shapes without the Slab calibration mesh.
fn create_mesh(shape: PrimitiveShape, size: &[f64]) -> mesh::IndexedTriangleSet {
    match shape {
        PrimitiveShape::Cube => mesh::its_make_cube(size[0], size[1], size[2]),
        PrimitiveShape::Cylinder | PrimitiveShape::Disc => {
            let radius = 0.5 * size[0];
            mesh::its_make_cylinder(radius, size[1], primitive_angle_step(radius))
        }
        PrimitiveShape::Sphere => {
            let radius = 0.5 * size[0];
            mesh::its_make_sphere(radius, primitive_angle_step(radius))
        }
        PrimitiveShape::Cone => {
            let radius = 0.5 * size[0];
            mesh::its_make_cone(radius, size[1], primitive_angle_step(radius))
        }
        PrimitiveShape::Torus => {
            let tube_radius = 0.5 * size[1];
            let radius = 0.5 * size[0] + tube_radius;
            mesh::its_make_torus(
                radius,
                tube_radius,
                primitive_angle_step(radius + tube_radius),
                primitive_angle_step(tube_radius),
            )
        }
    }
}

/// The primitive mesh before centering: exact generator output, then
/// `orient_for_cooling` for non-cube shapes.
pub fn create_primitive_mesh(
    shape: PrimitiveShape,
    size: &[f64],
    fan_direction: FanDirection,
) -> Result<ProjectMesh, SliceError> {
    validate_size(shape, size)?;
    let (mut vertices, triangles) = create_mesh(shape, size);
    if shape != PrimitiveShape::Cube {
        orient_for_cooling(&mut vertices, &triangles, fan_direction);
    }
    let vertices = vertices
        .into_iter()
        .map(|vertex| {
            Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            )
        })
        .collect();
    Ok(ProjectMesh::new(vertices, triangles, Vec::new()))
}

fn validate_size(shape: PrimitiveShape, size: &[f64]) -> Result<(), SliceError> {
    if size.len() != shape.size_len()
        || size.iter().any(|value| !value.is_finite() || *value <= 0.0)
    {
        return Err(SliceError::InvalidInput(
            "invalid primitive size".to_owned(),
        ));
    }
    Ok(())
}

impl PlaterSession {
    /// `GLCanvas3D::get_size_proportional_to_max_bed_size(0.1)` over the current bed.
    fn primitive_side(&self) -> f64 {
        let (min, max) = crate::project::plate_bounds::shape(self.project.settings());
        0.1 * (max[0] - min[0]).max(max[1] - min[1])
    }

    /// `primitive_size_fields(type_name)` (`GUI_ObjectList.cpp:2547-2564`).
    pub fn primitive_size_fields(&self, shape: PrimitiveShape) -> Vec<PrimitiveSizeField> {
        shape.fields(self.primitive_side())
    }

    fn oriented_mesh(
        &self,
        shape: PrimitiveShape,
        size: &[f64],
    ) -> Result<IndexedMesh, SliceError> {
        validate_size(shape, size)?;
        let (mut vertices, triangles) = create_mesh(shape, size);
        if shape != PrimitiveShape::Cube {
            let fan_direction = self.project.settings().printer.remaining.fan_direction;
            orient_for_cooling(&mut vertices, &triangles, fan_direction);
        }
        Ok((vertices, triangles))
    }

    /// `ObjectList::load_shape_object` (`GUI_ObjectList.cpp:2755-2787`) plus
    /// `load_mesh_object` (`:2789-2843`) for one explicit size vector.
    /// `selection_active` is `selection.get_object_idx() != -1`: a selected
    /// object leaves the action a no-op. Returns the new object's index.
    pub fn add_primitive(
        &mut self,
        shape: PrimitiveShape,
        size: &[f64],
        selection_active: bool,
    ) -> Result<Option<usize>, SliceError> {
        if selection_active {
            return Ok(None);
        }
        let (vertices, triangles) = self.oriented_mesh(shape, size)?;
        let identify = self.next_identify_id();
        let object = self
            .project
            .add_primitive_object(shape.name(), vertices, triangles, identify);
        let build_volume = clipboard_grid::build_volume(self);
        let center = clipboard_grid::center(&build_volume);
        let cell = clipboard_grid::nearest_empty_cell(
            self,
            &build_volume,
            [center[0] as f32, center[1] as f32],
            [10.0, 10.0],
        );
        let placement = Transform3d::IDENTITY.pretranslated(Point3d::new(
            f64::from(cell[0]),
            f64::from(cell[1]),
            0.0,
        ));
        self.project.set_instance_transform(object, 0, placement);
        self.project.ensure_objects_on_bed(&[object]);
        let transform = self.project.objects()[object].instances()[0].transform();
        self.project.set_instance_assemble(object, 0, transform);
        self.notify_instance_update((object, 0), true);
        Ok(Some(object))
    }

    /// `ObjectList::load_generic_subobject` (`GUI_ObjectList.cpp:2645-2753`)
    /// with one explicit size vector: adds a prim/negative/modifier/support
    /// volume to `object`'s selected `instance`. Returns the new volume index.
    pub fn add_part(
        &mut self,
        (object, instance): (usize, usize),
        shape: PrimitiveShape,
        size: &[f64],
        part_type: PartType,
    ) -> Result<usize, SliceError> {
        self.check(object, instance)?;
        validate_size(shape, size)?;
        let (vertices, triangles) = create_mesh(shape, size);
        let name = format!("Generic-{}", shape.name());
        let (volume_type, precise_seam, _) = part_type.project_target();
        let index = self.project.add_primitive_part(
            (object, instance),
            &name,
            (vertices, triangles),
            (volume_type, precise_seam),
        )?;
        self.finish_object_edit(object);
        Ok(index)
    }

    /// Validate a primitive size vector before the web layer takes a snapshot.
    pub fn check_primitive_size(
        &self,
        shape: PrimitiveShape,
        size: &[f64],
    ) -> Result<(), SliceError> {
        validate_size(shape, size)
    }

    /// Ask `ObjectList::set_volume_type`'s preflight before taking a snapshot.
    pub fn check_part_type(
        &self,
        selection: &[(usize, usize)],
        target: PartType,
    ) -> Result<bool, SliceError> {
        let (new_type, precise_seam, preserve) = target.project_target();
        self.project
            .check_volume_type(selection, new_type, precise_seam, preserve)
    }

    /// `ObjectList::set_volume_type` (`GUI_ObjectList.cpp:6006-6193`).
    pub fn set_part_type(
        &mut self,
        selection: &[(usize, usize)],
        target: PartType,
    ) -> Result<bool, SliceError> {
        let (new_type, precise_seam, preserve) = target.project_target();
        let changed = self
            .project
            .set_volume_type(selection, new_type, precise_seam, preserve)?;
        if changed {
            let objects: std::collections::BTreeSet<usize> = selection
                .iter()
                .map(|&(object, _)| object)
                .filter(|&object| self.project.objects().get(object).is_some())
                .collect();
            for object in objects {
                self.finish_object_edit(object);
            }
        }
        Ok(changed)
    }

    pub(super) fn finish_object_edit(&mut self, object: usize) {
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        let instances = self.project.objects()[object].instances().len();
        for instance in 0..instances {
            self.notify_instance_update((object, instance), false);
        }
    }
}
