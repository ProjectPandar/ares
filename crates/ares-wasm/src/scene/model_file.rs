use ares_core::{
    ModelFileDecisions, ModelFileFormat, SliceError, finish_model_file, leaf_name, read_model_file,
};

use super::{cad_scene, model_scene_with_name, pack_project_scene, project_scene};
use crate::SceneData;

/// Named browser open entry (`Plater::load_files`): suffix dispatch; `.3mf`
/// and `.step/.stp` keep their existing routes; `.stl` keeps the byte scene
/// with the filename object name; the other formats use the model boundary.
pub fn scene_from_bytes_named(filename: &str, input: &[u8]) -> Result<SceneData, SliceError> {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".3mf") {
        return ares_core::load_project(input).and_then(|project| project_scene(&project));
    }
    if lower.ends_with(".step") || lower.ends_with(".stp") {
        return ares_core::load_step_project(
            input,
            leaf_name(filename),
            ares_core::CadImportOptions::default(),
        )
        .and_then(|project| cad_scene(&project, "step"));
    }
    if let Some(format) = ModelFileFormat::from_filename(filename) {
        if format == ModelFileFormat::Stl {
            return ares_core::load_model(input)
                .map(|model| model_scene_with_name(&model, leaf_name(filename)));
        }
        let loaded = read_model_file(filename, input)?;
        let info = loaded.info().clone();
        let project =
            finish_model_file(loaded, ModelFileDecisions::default(), 0.0, [100.0, 100.0])?;
        return pack_project_scene(
            &project,
            format.word(),
            Vec::new(),
            super::SceneExtras {
                filament_slots: None,
                model_file: Some(info),
                plate_rule_values: std::collections::BTreeMap::new(),
                calibration_edits: None,
            },
        );
    }
    let loaded = read_model_file(filename, input)?;
    let info = loaded.info().clone();
    let project = finish_model_file(loaded, ModelFileDecisions::default(), 0.0, [100.0, 100.0])?;
    pack_project_scene(
        &project,
        info.format.word(),
        Vec::new(),
        super::SceneExtras {
            filament_slots: None,
            model_file: Some(info),
            plate_rule_values: std::collections::BTreeMap::new(),
            calibration_edits: None,
        },
    )
}
