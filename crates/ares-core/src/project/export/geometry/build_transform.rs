use super::{Part, Transform3d};
use crate::{Point3d, SliceError, project::model_xml::build_transform::BuildTransform};

#[derive(Debug, Default, PartialEq)]
pub(super) struct PlainBuildTransform(Transform3d);

impl BuildTransform for PlainBuildTransform {
    fn parse(value: &str) -> Result<Self, SliceError> {
        <Transform3d as BuildTransform>::parse(value).map(Self)
    }
}

impl PlainBuildTransform {
    pub(super) fn ground(instance: Transform3d, parts: &[Part]) -> Transform3d {
        // Model.cpp:1644-1672,1896-1920 applies one Z correction to the whole object.
        let min_z = parts
            .iter()
            .map(|part| {
                let [a, b, c, shift] = instance.then(part.transform).as_matrix()[2];
                part.mesh
                    .vertices
                    .iter()
                    .map(|p| {
                        let [x, y, z] = p.map(f64::from);
                        a * x + b * y + c * z
                    })
                    .fold(f64::INFINITY, f64::min)
                    + shift
            })
            .fold(f64::INFINITY, f64::min);
        if min_z == 0.0 {
            instance
        } else {
            instance.pretranslated(Point3d::new(0.0, 0.0, -min_z))
        }
    }
}
