use super::super::super::super::Transform3d;
use super::super::Instance;

use super::super::super::super::Transform3d;
use super::super::Instance;
use crate::SliceError;
use crate::project::model_settings::ObjectSettings;

pub(super) fn saved_instance(
    instance: &crate::ProjectInstance,
    (_object, _settings): (&crate::ProjectObject, &ObjectSettings),
    _allow_build_transform: bool,
) -> Result<Instance, SliceError> {
    let transform = instance.transform();
    let translation_only = transform.without_translation() == Transform3d::IDENTITY;
    let mut saved = if translation_only {
        let offset = transform.to_column_major();
        Instance::at([offset[12], offset[13], offset[14]])
    } else {
        Instance {
            transform,
            printable: instance.printable(),
            assemble: None,
        }
    };
    // Instance::at forces printable for freshly placed instances; the
    // saved projection always carries the loaded flag instead
    // (bbs_3mf.cpp:7425,7875).
    saved.printable = instance.printable();
    saved.assemble = instance.assemble();
    Ok(saved)
}
