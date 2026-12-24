//! `PrintObject::generate_support_material:966-986`, before its generation guard.
use super::{build_plate_tilt_slope, layer_input::LayerInput, tree};
use crate::{
    FloatOrPercent, ObjectRef, PrintWarning, SliceError,
    project_slice::fill_entities::PreparedPostFillEntities,
};

pub(in crate::project_slice) fn check(
    prepared: &PreparedPostFillEntities,
    context: &mut crate::SlicerContext,
) -> Result<Vec<PrintWarning>, SliceError> {
    if context.no_check {
        return Ok(Vec::new());
    }
    let horizontal = &prepared.predecessor.predecessor.predecessor.predecessor;
    let traversal = &horizontal.predecessor;
    let settings = &traversal.resolved.views.full;
    let tilt_slope = build_plate_tilt_slope(&settings.printer.remaining);
    let mut warnings = Vec::new();
    for source in &traversal.objects {
        context.check_canceled()?;
        let input = &source
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        let (compensated, _) = input.as_parts();
        let (post_regions, slices) = compensated.as_parts();
        let plan = &post_regions.plan;
        let object = &traversal
            .resolved
            .objects
            .iter()
            .find(|resolved| resolved.source_object_index == plan.source_object_index)
            .expect("planned support object retains its resolved configuration")
            .object;
        if object.enable_support.0 || object.enforce_support_layers.0 > 0 {
            continue;
        }
        context.set_status(50, format_args!("Checking support necessity"), 0);
        context.check_canceled()?;
        let layers = plan
            .layers
            .iter()
            .enumerate()
            .map(|(index, layer)| LayerInput {
                slices: &slices[index],
                regions: &[],
                height: layer.height,
            })
            .collect::<Vec<_>>();
        let first_nozzle = settings.project.print.nozzle_diameter.0[0].0;
        let width = match object.line_width {
            FloatOrPercent::Float(width) => width,
            FloatOrPercent::Percent(percent) => first_nozzle * percent.0 / 100.0,
        };
        let floor = super::global_belt_floor(plan, &settings.printer.remaining);
        let source_object = &traversal.project.objects()[plan.source_object_index];
        let link_object = ObjectRef::object(source_object.id(), source_object.name());
        if let Some(warning) = tree::is_support_necessary(
            (object, link_object),
            &layers,
            (width, traversal.scale, tilt_slope),
            |index| floor.map(|floor| (floor, plan.layers[index].print_z)),
            context.cancel_ref(),
        )? {
            context.report_object_warning(&warning);
            warnings.push(warning);
        }
    }
    Ok(warnings)
}
