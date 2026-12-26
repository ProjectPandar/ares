use super::super::DirectSliceArgs;

/// `OrcaSlicer.cpp:1355,4246-4262`: with STL input `--printer-technology` only seeds the
/// technology state. `FFF` changes nothing; `SLA` exits at the late check, which loaded-preset
/// routes run after the filament, compatibility and palette stages, and which the no-preset
/// routes below run once their models load.
pub(super) fn stl_technology_route(args: &DirectSliceArgs, technology: &[String]) -> bool {
    let stl = all_stl_inputs(args);
    let presets = args.load_settings.is_some() || args.load_filaments.is_some();
    let loaded = presets
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && (args.selection.is_some()
            || args.info
            || args.export_3mf.is_some()
            || args.export_settings.is_some()
            || args.export_stl
            || args.export_stls.is_some());
    let bare_action = !presets
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && args.export_settings.is_none()
        && (args.selection.is_some() || args.info || args.export_3mf.is_some() || args.export_stl);
    stl && match technology.last().map(String::as_str) {
        Some("FFF") => true,
        Some("SLA") => loaded || bare_action,
        _ => false,
    }
}

fn all_stl_inputs(args: &DirectSliceArgs) -> bool {
    !args.inputs.is_empty()
        && args
            .inputs
            .iter()
            .all(|input| crate::input_extension(input).as_deref() == Some("stl"))
}

pub(super) fn stl_slice_route(args: &DirectSliceArgs) -> bool {
    all_stl_inputs(args)
        && args.selection.is_some()
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && args.export_3mf.is_none()
        && args.export_settings.is_none()
        && !args.export_stl
        && args.export_stls.is_none()
}

pub(super) fn stl_metadata_route(args: &DirectSliceArgs) -> bool {
    let actions = usize::from(args.info)
        + usize::from(args.inspect_mesh.is_some())
        + usize::from(args.inspect_paint.is_some());
    all_stl_inputs(args)
        && args.selection.is_none()
        && args.export_3mf.is_none()
        && args.export_settings.is_none()
        && !args.export_stl
        && args.export_stls.is_none()
        && actions == 1
}

pub(super) fn stl_model_export_route(args: &DirectSliceArgs) -> bool {
    let actions = usize::from(args.export_stl)
        + usize::from(args.export_stls.is_some())
        + usize::from(args.export_3mf.is_some());
    all_stl_inputs(args)
        && args.selection.is_none()
        && args.export_settings.is_none()
        && !args.info
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && actions == 1
}

pub(super) fn stl_export_settings_route(args: &DirectSliceArgs) -> bool {
    all_stl_inputs(args)
        && args.export_settings.is_some()
        && !args.info
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && args.export_3mf.is_none()
        && !args.export_stl
        && args.export_stls.is_none()
}

pub(super) fn stl_sliced_export_3mf_route(args: &DirectSliceArgs) -> bool {
    all_stl_inputs(args)
        && args.export_3mf.is_some()
        && args.export_settings.is_none()
        && !args.export_stl
        && args.export_stls.is_none()
        && !args.info
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && match args.inputs.len() {
            1 => matches!(args.selection, Some(0 | 1)),
            _ => args.selection == Some(0) && args.arrange.forced(),
        }
}

pub(super) fn missing_input_route(args: &DirectSliceArgs) -> bool {
    args.inputs.iter().any(|input| !input.exists())
        && (args.selection.is_some()
            || args.info
            || args.inspect_mesh.is_some()
            || args.inspect_paint.is_some()
            || args.export_3mf.is_some()
            || args.export_settings.is_some()
            || args.export_stl
            || args.export_stls.is_some())
}
