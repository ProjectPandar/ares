//! `Print.cpp:2177-2210`: belt-brim warnings, emitted in object order.

use crate::{
    BeltRotationAxis, ProcessBrimType, Project,
    project::effective_config::types::BoundedResolvedProjectConfig,
};
use crate::{ObjectRef, ValidationWarning};

fn has_tilted_belt(settings: &crate::ProjectSettings) -> bool {
    let printer = &settings.printer.remaining;
    let axis = printer.belt_slice_rotation;
    let tilt = printer.belt_slice_rotation_angle.0.abs();
    printer.belt_printer.0
        && matches!(axis, BeltRotationAxis::X | BeltRotationAxis::Y)
        && (1.0..=85.0).contains(&tilt)
}

fn wants_belt_brim(settings: &crate::ProjectSettings, object: &crate::ObjectOptions) -> bool {
    object.brim_type != ProcessBrimType::NoBrim
        && if object.brim_type == ProcessBrimType::InnerOnly {
            object.brim_width.0 > 0.0
        } else {
            object.brim_width.0 > 0.0
                || settings.process.object.leading_brim_length.0 > 0.0
                || settings.process.object.extra_brim_width.0 > 0.0
        }
}

fn tilt_warning(tilt: f64, source: &crate::ProjectObject) -> Option<ValidationWarning> {
    let (text, key) = if tilt > 85.0 {
        (
            "The belt is too steep for a brim, so no brim will be generated.",
            "brim_width",
        )
    } else {
        (
            "A brim is only generated when the belt is tilted. Set a belt tilt angle, or remove the brim setting.",
            "brim_type",
        )
    };
    Some(ValidationWarning::from_check(
        text,
        Some(key),
        Some(ObjectRef::from_object(source)),
    ))
}

fn gap_warning(
    settings: &crate::ProjectSettings,
    options: &crate::ObjectOptions,
    source: &crate::ProjectObject,
) -> Option<ValidationWarning> {
    (settings.process.object.leading_brim_length.0 > 0.0 && options.brim_object_gap.0 > 0.0)
        .then(|| {
            ValidationWarning::from_check(
                "Brim-object gap separates the leading brim from the object's leading edge, which is the edge it is meant to anchor. Set the gap to 0 when using leading brim length.",
                Some("brim_object_gap"),
                Some(ObjectRef::from_object(source)),
            )
        })
}

pub(super) fn warnings(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Vec<ValidationWarning> {
    let settings = &resolved.views.full;
    let belt_printer = settings.printer.remaining.belt_printer.0;
    let tilt = settings.printer.remaining.belt_slice_rotation_angle.0.abs();
    let tilted = has_tilted_belt(settings);
    let print_objects = || {
        resolved
            .objects
            .iter()
            .filter(|object| !object.print_objects.is_empty())
            .flat_map(|object| {
                let source = &project.objects()[object.source_object_index];
                std::iter::repeat_n((object, source), object.print_objects.len())
            })
    };
    let mut out = Vec::new();
    if belt_printer {
        for (object, source) in print_objects() {
            let options = &object.object;
            if !wants_belt_brim(settings, options) {
                continue;
            }
            if !tilted && let Some(warning) = tilt_warning(tilt, source) {
                out.push(warning);
            }
            if matches!(
                options.brim_type,
                ProcessBrimType::AutoBrim | ProcessBrimType::BrimEars | ProcessBrimType::Painted
            ) {
                out.push(ValidationWarning::from_check(
                    "Belt printers support outer and inner brim only. Auto, Mouse ear and Painted brim are printed as Outer brim only, using Brim width.",
                    Some("brim_type"),
                    Some(ObjectRef::from_object(source)),
                ));
            }
            if let Some(warning) = gap_warning(settings, options, source) {
                out.push(warning);
            }
        }
        let has_belt_brim = tilted
            && print_objects().any(|(object, _)| {
                let options = &object.object;
                !options.belt_purge_tower_object.0
                    && options.brim_type != ProcessBrimType::NoBrim
                    && options.raft_layers.0 <= 0
                    && wants_belt_brim(settings, options)
            });
        if has_belt_brim && print_objects().count() > 1 {
            out.push(ValidationWarning::from_check(
                "Leading brim length extends ahead of each object along the belt, and Arrange does not reserve that space. Leave room between objects.",
                Some("leading_brim_length"),
                None,
            ));
        }
    } else {
        for (object, source) in print_objects() {
            if object.object.brim_type == ProcessBrimType::LeadingEdgeOnly {
                out.push(ValidationWarning::from_check(
                    "\"Leading edge only\" brim applies to belt printers. On this printer it is printed as an ordinary outer brim.",
                    Some("brim_type"),
                    Some(ObjectRef::from_object(source)),
                ));
            }
        }
    }
    out
}
