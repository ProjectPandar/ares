use ares_core::AssemblyError;

pub(crate) fn validate(args: &crate::args::DirectSliceArgs) -> Result<(), AssemblyError> {
    let invalid = |message: &str| AssemblyError::Invalid(message.into());
    let first_is_3mf = args
        .inputs
        .first()
        .and_then(|path| path.extension())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"));
    if !args.clone_objects.is_empty() {
        if first_is_3mf {
            return Err(invalid(
                "can not load 3mf when set loaded_filament_ids or clone_objects",
            ));
        }
        if let Some((index, value)) = args
            .clone_objects
            .iter()
            .copied()
            .enumerate()
            .find(|&(_, value)| value > 512)
        {
            return Err(AssemblyError::Invalid(format!(
                "invalid clone count {value} at index {}, max 512",
                index + 1
            )));
        }
        return Err(invalid(
            "Invalid params: can not set assemble and clone_objects together.",
        ));
    }
    if first_is_3mf && !args.load_filament_ids.is_empty() {
        return Err(invalid(
            "can not load 3mf when set loaded_filament_ids or clone_objects",
        ));
    }
    let max = crate::direct_stl::filament_ids::preset_count(args) as i32;
    if let Some((index, id)) = args
        .load_filament_ids
        .iter()
        .copied()
        .enumerate()
        .find(|&(_, id)| id > max)
    {
        return Err(AssemblyError::Invalid(format!(
            "invalid filament_id {id} at index {}, max {max}",
            index + 1
        )));
    }
    if args.inputs.is_empty() {
        return Err(invalid(
            "Invalid params: --assemble needs at least one input model.",
        ));
    }
    Ok(())
}
