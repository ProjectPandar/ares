use super::super::super::super::{Transform3d, model_settings::ObjectSettings};
use super::super::{Instance, deferred};
use super::transform::supports_build_transform;
use crate::SliceError;

pub(super) fn saved_instance(
    instance: &crate::ProjectInstance,
    (object, settings): (&crate::ProjectObject, &ObjectSettings),
    allow_build_transform: bool,
) -> Result<Instance, SliceError> {
    let transform = instance.transform();
    let translation_only = transform.without_translation() == Transform3d::IDENTITY;
    if !allow_build_transform
        && !translation_only
        && !object.volumes().is_empty()
        && (!instance.auto_drop() || !supports_build_transform(object, settings, transform))
    {
        return Err(deferred("saved model metadata or transforms"));
    }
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
