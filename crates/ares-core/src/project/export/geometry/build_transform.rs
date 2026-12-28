use super::Transform3d;
use crate::{SliceError, project::model_xml::build_transform::BuildTransform};

#[derive(Debug, Default, PartialEq)]
pub(super) struct PlainBuildTransform(Transform3d);

impl BuildTransform for PlainBuildTransform {
    fn parse(value: &str) -> Result<Self, SliceError> {
        <Transform3d as BuildTransform>::parse(value).map(Self)
    }
}
