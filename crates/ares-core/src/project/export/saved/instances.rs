use super::super::super::super::Transform3d;
use super::super::super::super::Transform3d;
use super::super::Instance;
use super::super::Instance;
use crate::ProjectInstance;

pub(super) fn saved_instance(instance: &ProjectInstance) -> Instance {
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
    saved
}
