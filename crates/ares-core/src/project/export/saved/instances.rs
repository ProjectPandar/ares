use super::super::super::super::{Transform3d, model_settings::ObjectSettings};
use super::super::{Instance, deferred};
use super::transform::{safe_name, supports_build_transform};
use crate::SliceError;

pub(super) fn saved_instance(
    instance: &crate::ProjectInstance,
    (object, settings, sliced_route): (&crate::ProjectObject, &ObjectSettings, bool),
) -> Result<Instance, SliceError> {
    let transform = instance.transform();
    let translation_only = transform.without_translation() == Transform3d::IDENTITY;
    // The sliced route keeps refusing non-printable instances (its own
    // validation in sliced/object_ids.rs:26-38 does the same); the unsliced
    // writer emits the flag verbatim (bbs_3mf.cpp:7874-7875).
    if (sliced_route && !instance.printable())
        || !safe_name(object.name())
        || (!translation_only
            && (!instance.auto_drop()
                || !supports_build_transform(object, settings, transform, sliced_route)))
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
