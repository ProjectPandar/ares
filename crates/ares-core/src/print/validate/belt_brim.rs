use crate::{
    ObjectRef, ProcessBrimType, Project, ValidationWarning,
    project::effective_config::types::BoundedResolvedProjectConfig,
};

pub(super) fn warnings(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Vec<ValidationWarning> {
    let settings = &resolved.views.full;
    if !settings.printer.remaining.belt_printer.0 {
        return Vec::new();
    }
    const FALLBACK: &str = concat!(
        "Belt printers support outer and inner brim only. ",
        "Auto, Mouse ear and Painted brim are printed as Outer brim only, using Brim width.",
    );
    let process = &settings.process.object;
    let has_extension = process.leading_brim_length.0 > 0.0 || process.extra_brim_width.0 > 0.0;
    // Print.cpp:2169–2190 checks for a request, not for generated brim geometry.
    resolved
        .objects
        .iter()
        .filter(|object| {
            matches!(
                object.object.brim_type,
                ProcessBrimType::AutoBrim | ProcessBrimType::BrimEars | ProcessBrimType::Painted
            ) && (object.object.brim_width.0 > 0.0 || has_extension)
        })
        .flat_map(|object| {
            let source = &project.objects()[object.source_object_index];
            let warning = ValidationWarning::from_check(
                FALLBACK,
                Some("brim_type"),
                Some(ObjectRef::from_object(source)),
            );
            std::iter::repeat_n(warning, object.print_objects.len())
        })
        .collect()
}
