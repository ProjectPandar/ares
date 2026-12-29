use super::super::super::tool_ordering::ToolOrdering;

/// `ToolOrdering.cpp:1345-1356`: a plan that moves filaments names the head on
/// each of the ordering's own layers; otherwise the print-wide head applies.
pub(super) fn filament_heads(
    ordering: &ToolOrdering,
    print_wide: impl Fn(usize) -> i64 + Copy,
) -> impl Iterator<Item = (usize, i64)> {
    let plan = ordering
        .layered_group
        .as_ref()
        .filter(|group| group.is_dynamic());
    let head = move |layer: usize, filament: usize| {
        plan.map_or_else(
            || print_wide(filament),
            |group| i64::from(group.extruder_id(filament, layer as i32)),
        )
    };
    ordering
        .layers
        .iter()
        .enumerate()
        .flat_map(move |(layer, tools)| {
            tools
                .extruders
                .iter()
                .map(move |&filament| (filament, head(layer, filament)))
        })
}
