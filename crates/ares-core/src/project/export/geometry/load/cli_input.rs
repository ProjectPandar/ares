use super::super::PlainLoadOptions;

pub(super) fn cli_input(
    model: crate::CliModel,
    options: &PlainLoadOptions<'_>,
    index: usize,
) -> crate::CliModel {
    let clones = options
        .clone_objects
        .get(index)
        .copied()
        .filter(|&count| count > 1)
        .unwrap_or(1);
    let slot = options
        .load_filament_ids
        .get(index)
        .copied()
        .filter(|&id| id > 0);
    model.with_cli_objects(slot, u16::try_from(clones).unwrap_or(u16::MAX))
}
