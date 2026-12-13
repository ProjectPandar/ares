use super::super::super::super::{Transform3d, model_settings::ObjectSettings};
use super::super::{Instance, deferred};
use super::transform::{folded_instance_transform, safe_name, supports_build_transform};
use crate::SliceError;

pub(super) fn saved_instance(
    instance: &crate::ProjectInstance,
    (object, settings, sliced_route, fold_volume): (
        &crate::ProjectObject,
        &ObjectSettings,
        bool,
        Option<Transform3d>,
    ),
) -> Result<Instance, SliceError> {
    let transform = instance.transform();
    let effective = fold_volume.map_or(transform, |volume| {
        folded_instance_transform(transform, volume)
    });
    let translation_only = effective.without_translation() == Transform3d::IDENTITY;
    if !instance.printable()
        || !safe_name(object.name())
        || (!translation_only
            && (!instance.auto_drop()
                || !supports_build_transform(object, settings, transform, sliced_route)))
    {
        return Err(deferred("saved model metadata or transforms"));
    }
    let mut saved = if translation_only {
        let offset = effective.to_column_major();
        Instance::at([offset[12], offset[13], offset[14]])
    } else {
        Instance {
            transform: effective,
            printable: instance.printable(),
            assemble: None,
        }
    };
    saved.assemble = instance.assemble();
    Ok(saved)
}
