//! Assembly slicing through the ordinary CLI preset overlay
//! (`OrcaSlicer.cpp:2475-2526`).
use super::{
    LoadSettingsSliceRequest, Placement, ProjectInput, ProjectSource, slice_source,
    with_load_settings_source,
};
use crate::{GenerationMetadata, SliceError, SlicerContext};

/// Slices one assembly plate with the ordinary CLI preset overlay.
pub async fn slice_assembly(
    assembly: &crate::Assembly<'_>,
    request: LoadSettingsSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    let LoadSettingsSliceRequest {
        filename,
        catalog_json,
        loaded_sources,
        uptodate,
        settings,
        filaments,
        plate,
        overrides,
        placement,
        orient,
        sliced_plate,
    } = request;
    let palette = assembly.obj_colours();
    let mut expanded_filaments = filaments.to_vec();
    let palette_overrides = if palette.is_empty() {
        None
    } else {
        if filaments.is_empty() {
            return Err(SliceError::ColoredObjMissingFilaments);
        }
        if overrides.contains_key("filament_colour") {
            return Err(SliceError::ColoredObjFilamentColourOverride);
        }
        if filaments.len() < palette.len() {
            expanded_filaments.extend(std::iter::repeat_n(
                filaments[0],
                palette.len() - filaments.len(),
            ));
        }
        let colours = palette
            .iter()
            .map(|colour| {
                let channel = |index: usize| ((colour[index] * 255.0) as i32).clamp(0, 255);
                format!(
                    "#{:02X}{:02X}{:02X}{:02X}",
                    channel(0),
                    channel(1),
                    channel(2),
                    channel(3)
                )
            })
            .collect::<Vec<_>>();
        Some(overrides.clone().with_filament_colour(&colours))
    };
    let request = LoadSettingsSliceRequest {
        filename,
        catalog_json,
        loaded_sources,
        uptodate,
        settings,
        filaments: &expanded_filaments,
        plate,
        overrides: palette_overrides.as_ref().unwrap_or(overrides),
        placement,
        orient,
        sliced_plate,
    };
    let input = ProjectInput::Assembly(assembly);
    if request.placement != Placement::Arrange
        && request.settings.is_empty()
        && request.filaments.is_empty()
    {
        return slice_source(
            ProjectSource {
                filename,
                loaded: None,
                input,
                plate: request.plate,
                profile: None,
                refresh: None,
                system_catalog: None,
                overrides: request.overrides,
                validate_print: true,
                validate_post_process: input.has_embedded_3mf(),
                validate_config: true,
                validate_loaded_config: true,
                stop_after_validation: false,
                skip_modified_gcodes: false,
                allow_mix_temp: false,
                cli: true,
                cli_mixed_filament_checks: true,
                orient: false,
                transforms: context.cli_saved_transforms().to_vec(),
                upward: None,
                sliced_plate: Some(request.sliced_plate),
                max_triangle_count: 0,
                custom_gcodes: None,
                downward: None,
                hub_ams: None,
                edits: &crate::plater::NO_EDITS,
                orientation_diagnostic: None,
            },
            metadata,
            false,
            context,
        )
        .map(|processed| processed.gcode);
    }
    let bytes = assembly.archive().map_or(&[][..], |file| file.bytes);
    with_load_settings_source((input, bytes, None), request, None, false, |source| {
        slice_source(source, metadata, false, context)
    })
    .map(|processed| processed.gcode)
}

/// Loads, arranges/places, and exports binary STLs for an assembly list
/// (`OrcaSlicer.cpp:5375-5606,6364-6379`).
pub fn export_assembly_stls(
    assembly: &crate::Assembly<'_>,
    request: LoadSettingsSliceRequest<'_>,
) -> Result<Vec<crate::StlExport>, SliceError> {
    let input = ProjectInput::Assembly(assembly);
    let bytes = assembly.archive().map_or(&[][..], |file| file.bytes);
    with_load_settings_source((input, bytes, None), request, None, false, |source| {
        let project = crate::project_slice::load_assembly_project_for_export(source)?;
        crate::project::export_project_stls(&project, "")
    })
}

/// Loads, arranges/places, optionally slices, and packages an assembly list to 3MF
/// (`OrcaSlicer.cpp:823-1097,5375-5606,6389,7340-7405`, `bbs_3mf.cpp:6418`).
pub fn export_assembly_3mf(
    assembly: &crate::Assembly<'_>,
    (request, export): (
        LoadSettingsSliceRequest<'_>,
        crate::AssembleExportRequest<'_>,
    ),
    context: SlicerContext<'_>,
    completed: &mut Vec<(u32, crate::SlicedPlate)>,
    on_plate: impl FnMut(u32, &[u8], &crate::SlicedPlate) -> Result<(), SliceError>,
) -> Result<Vec<u8>, SliceError> {
    let input = ProjectInput::Assembly(assembly);
    let bytes = assembly.archive().map_or(&[][..], |file| file.bytes);
    with_load_settings_source((input, bytes, None), request, None, false, |source| {
        let project = crate::project_slice::load_assembly_project_for_export(source)?;
        crate::project::export_assembled_project_3mf(&project, export, context, completed, on_plate)
    })
}
