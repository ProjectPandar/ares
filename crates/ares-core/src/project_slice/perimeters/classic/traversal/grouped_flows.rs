use super::PreparedPostClassicTraversal;
use crate::{
    FloatOrPercent, ObjectOptions, SliceError,
    print::nozzle_diameters::NozzleDiameters,
    project_slice::perimeters::{
        flow::{FlowContext, PerimeterFlowRole, resolve_role_flow},
        types::PostPerimeterInputPrintObject,
    },
};

impl PreparedPostClassicTraversal {
    /// `LayerRegion::flow` reads the print config at each call, so the steps after filament
    /// grouping (`SeamPlacer.cpp:710,736`, `AvoidCrossingPerimeters.cpp:520-559`) see the grouped
    /// map.
    pub(in crate::project_slice) fn resolve_grouped_wall_flows(
        &mut self,
    ) -> Result<(), SliceError> {
        let full = &self.resolved.views.full;
        let grouped = &full.project.gcode.filament_map;
        if *grouped == self.resolved.applied_filament_map {
            return Ok(());
        }
        let nozzle_diameters = self.resolved.nozzle_diameters(grouped);
        for object in &mut self.objects {
            let input = &mut object
                .predecessor
                .predecessor
                .predecessor
                .predecessor
                .object;
            let source_object_index = input.identity().0;
            let options = &self
                .resolved
                .objects
                .iter()
                .find(|resolved| resolved.source_object_index == source_object_index)
                .expect("print object retains its resolved source")
                .object;
            resolve_wall_flows(
                input,
                options,
                full.process.print.initial_layer_line_width,
                nozzle_diameters,
            )?;
        }
        Ok(())
    }
}

fn resolve_wall_flows(
    input: &mut PostPerimeterInputPrintObject,
    object: &ObjectOptions,
    initial_layer_width: FloatOrPercent,
    nozzle_diameters: NozzleDiameters<'_>,
) -> Result<(), SliceError> {
    let (post_region, _) = input.object.as_parts();
    let (plan, _, regions) = post_region.as_parts();
    for record in input.records.iter_mut().flatten() {
        let context = FlowContext {
            layer: &plan.layers[record.planned_layer_index],
            initial_layer_width,
            region: regions[record.current.region_index].as_parts().1,
            object,
            nozzle_diameters,
        };
        record.perimeter_flow = resolve_role_flow(context, PerimeterFlowRole::Internal)?;
        record.ext_perimeter_flow = resolve_role_flow(context, PerimeterFlowRole::External)?;
    }
    Ok(())
}
