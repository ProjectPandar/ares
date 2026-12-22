use super::super::context::Context;
use super::Memory;

pub(in crate::project_slice::gcode_emit::tool_ordering::recommend::filament_group) fn select_best_group_for_ams(
    context: &Context,
    primary: Vec<usize>,
    mut memory: Memory,
) -> Vec<usize> {
    let remembered = std::iter::from_fn(|| memory.pop()).map(|candidate| {
        let mut map = vec![0; context.total];
        for (&id, head) in context.used.iter().zip(candidate.labels) {
            map[id] = head;
        }
        map
    });
    // Final select_best_group_for_ams: a filament switcher returns the first
    // candidate (FilamentGroup.cpp:482-483), and empty headless machine
    // inventory also returns the first (:491-495).
    std::iter::once(primary)
        .chain(remembered)
        .next()
        .expect("primary grouping candidate")
}
