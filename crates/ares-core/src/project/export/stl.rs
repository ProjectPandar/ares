use std::collections::BTreeMap;

use super::{
    SavedPlate, invalid, placed_stl_model, project_settings::unsliced_stl_settings, write_package,
    write_project_settings_raw,
};
use crate::profiles::entry::load_settings::with_load_settings_source;
use crate::project_slice::{ProjectInput, load_and_place_with_arrange_options};
use crate::{
    ConfigOverrides, ImportedStl, LoadSettingsRequest, LoadSettingsSliceRequest, Placement,
    SliceError,
};

/// Export a single imported STL with the same preset composition used by direct slicing.
pub fn export_imported_stl_3mf(
    model: &ImportedStl,
    presets: LoadSettingsRequest<'_>,
    placement: Placement,
) -> Result<Vec<u8>, SliceError> {
    export_imported_stl_3mf_with_orientation(model, presets, placement, false)
}

/// Export an imported STL, optionally applying object Auto Orient before placement.
pub fn export_imported_stl_3mf_with_orientation(
    model: &ImportedStl,
    presets: LoadSettingsRequest<'_>,
    placement: Placement,
    orient: bool,
) -> Result<Vec<u8>, SliceError> {
    export_imported_stl_3mf_with_refresh(model, presets, placement, orient, false)
}

/// Export an imported STL with the CLI refresh flag applied at composition.
pub fn export_imported_stl_3mf_with_refresh(
    model: &ImportedStl,
    presets: LoadSettingsRequest<'_>,
    placement: Placement,
    orient: bool,
    uptodate: bool,
) -> Result<Vec<u8>, SliceError> {
    export_imported_stl_3mf_with_overrides(
        model,
        presets,
        (placement, orient, uptodate),
        &Default::default(),
    )
}

/// Export an imported STL with CLI settings applied on top of the loaded presets.
pub fn export_imported_stl_3mf_with_overrides(
    model: &ImportedStl,
    presets: LoadSettingsRequest<'_>,
    (placement, orient, uptodate): (Placement, bool, bool),
    overrides: &ConfigOverrides,
) -> Result<Vec<u8>, SliceError> {
    export_imported_stl_3mf_with_arrange_options(
        model,
        (presets, overrides),
        (placement, orient, uptodate),
        (false, None, false, None),
    )
}

/// Export an STL with the CLI's placement, Auto Orient and arrangement options.
pub fn export_imported_stl_3mf_with_arrange_options(
    model: &ImportedStl,
    (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
    (placement, orient, uptodate): (Placement, bool, bool),
    arrange: (bool, Option<bool>, bool, Option<bool>),
) -> Result<Vec<u8>, SliceError> {
    let filename = model.volume().name();
    if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
        return Err(invalid(
            "export requires a source filename without a directory",
        ));
    }
    let request = LoadSettingsSliceRequest {
        filename,
        catalog_json: None,
        loaded_sources: presets.loaded_sources,
        uptodate,
        settings: presets.settings,
        filaments: presets.filaments,
        plate: None,
        overrides,
        placement,
        orient,
        sliced_plate: &mut Default::default(),
    };
    // Model.cpp:2793–2808 records the import centering offset separately from pose.
    let source_offset = model
        .cli_source_offset()
        .or_else(|| orient.then(|| model.volume().stl_source_offset()));
    with_load_settings_source(
        (ProjectInput::ImportedStl(model), &[], None),
        request,
        None,
        false,
        |source| {
            let project = load_and_place_with_arrange_options(
                &source,
                source.profile.expect("loaded settings profile"),
                arrange,
            )?;
            // OrcaSlicer.cpp:4277–4283 validates composed settings before exporting.
            project
                .settings()
                .validate_loaded_config(&project.documents().project_settings_raw, true)?;
            let model = placed_stl_model(&project, source_offset, placement != Placement::Center)?;
            let raw = unsliced_stl_settings(&project, uptodate, source.overrides)?;
            let settings = write_project_settings_raw(&raw, false)?;
            let identify_id = (placement != Placement::None)
                .then(|| project.objects()[0].instances()[0].labeled_id());
            let saved_instance_ids: Vec<(usize, u32, u32)> = identify_id
                .map_or_else(Vec::new, |id| {
                    vec![(0, project.objects()[0].instances()[0].instance_id(), id)]
                });
            let saved_plates =
                (!saved_instance_ids.is_empty()).then(|| SavedPlate::plain(saved_instance_ids));
            write_package(
                &model.objects,
                settings,
                None,
                (
                    &BTreeMap::new(),
                    saved_plates.into_iter().collect(),
                    None,
                    (None, None),
                    Vec::new(),
                    None,
                    None,
                    None,
                ),
                None,
            )
        },
    )
}
