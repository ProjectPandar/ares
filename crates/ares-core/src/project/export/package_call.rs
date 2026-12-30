//! Shared entry for the package writer with the default non-published flags.

use crate::SliceError;

use super::{PackageMetadata, Sliced, geometry, scene, write_package_with};

pub(super) fn write_package(
    objects: &[geometry::Object],
    (settings, mesh_metadata): (Vec<u8>, &[(String, String)]),
    sliced: Option<Sliced>,
    metadata: PackageMetadata<'_>,
    (scene, skip_model, split_model): (Option<&scene::SceneLayout<'_>>, bool, bool),
) -> Result<Vec<u8>, SliceError> {
    write_package_with(
        objects,
        (settings, mesh_metadata),
        sliced,
        metadata,
        (scene, skip_model, split_model),
        false,
    )
}
