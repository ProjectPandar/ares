use super::super::super::super::{Transform3d, model_settings::ObjectSettings};
use super::super::{Instance, deferred};
use super::transform::{safe_name, supports_build_transform};
use crate::SliceError;

pub(super) fn saved_instance(
    instance: &crate::ProjectInstance,
    (object, settings, count, full_cli_slice, full_bambu): (
        &crate::ProjectObject,
        &ObjectSettings,
        usize,
        bool,
        bool,
    ),
) -> Result<Instance, SliceError> {
    let transform = instance.transform();
    let translation_only = transform.without_translation() == Transform3d::IDENTITY;
    if !instance.printable()
        || !safe_name(object.name())
        || (!translation_only && !full_cli_slice)
        || (!translation_only
            && (count > 1
                || !instance.auto_drop()
                || !supports_build_transform(object, settings, transform, full_bambu)))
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
    saved.assemble = instance.assemble();
    Ok(saved)
}
