//! A plate's custom G-codes as the layer slider's menu commits them
//! (`EVT_CUSTOMEVT_TICKSCHANGED`, `Plater.cpp:8195-8215`): the slider's whole
//! tick set replaces `Model::plates_custom_gcodes[curr_plate_index]`.

use std::collections::BTreeSet;

use super::PlaterSession;
use super::arrange_job::prepare::real_print_sequence;
use crate::{
    ConfigOverrides, CustomGCodeInfo, CustomGCodeMode, ProcessPrintSequence, ProfileRequest,
    ProfileSliceRequest, ProjectVolumeType, SliceError,
};

/// The layer slider's state for a plate: the mode its committed ticks carry and
/// whether a filament change can be added (`Preview::update_layers_slider_mode`,
/// `GUI_Preview.cpp:498-543`, through `IMSlider::SetModeAndOnlyExtruder`,
/// `IMSlider.cpp:365-384`, and `SetDrawMode`, `:358-363`).
pub struct LayerSliderMode {
    pub mode: CustomGCodeMode,
    pub can_change_colour: bool,
    pub only_extruder: i32,
    pub sequential: bool,
    pub spiral_vase: bool,
}

impl PlaterSession {
    /// The 0-based plate's slider mode. `one_extruder_printed_model` is always
    /// true: the per-object check of `update_layers_slider_mode` is commented
    /// out upstream (`GUI_Preview.cpp:518-536`), so a plate that prints gives
    /// MultiAsSingle and an empty one SingleExtruder.
    pub fn plate_slider_mode(&self, plate: usize) -> Result<LayerSliderMode, SliceError> {
        self.plate_index(plate)?;
        let settings = self.project.settings();
        let mut can_change_colour = true;
        let mut only_extruder = None;
        // `wxGetApp().filaments_cnt() > 1` (`GUI_Preview.cpp:508`).
        if settings.filament.gcode.filament_colour.0.len() > 1 {
            let filaments = self.plate_filaments(plate);
            can_change_colour = filaments.len() <= 1;
            only_extruder = filaments.into_iter().next();
        }
        // `m_is_spiral_vase` reads the composed config, which has no plate
        // overrides (`IMSlider.cpp:375-376`).
        let spiral_vase = settings.process.print.spiral_mode.0;
        let by_object = real_print_sequence(&self.project, &self.plates, plate)
            == ProcessPrintSequence::ByObject;
        Ok(LayerSliderMode {
            mode: if only_extruder.is_some() {
                CustomGCodeMode::MultiAsSingle
            } else {
                CustomGCodeMode::SingleExtruder
            },
            can_change_colour: can_change_colour && !spiral_vase && !by_object,
            only_extruder: only_extruder.unwrap_or(-1),
            sequential: by_object,
            spiral_vase,
        })
    }

    /// The slider's pause and template scripts from the same preset selection as slicing.
    pub fn plate_slider_gcodes_with_profiles<'a>(
        &self,
        plate: usize,
        request: impl ProfileRequest<'a>,
    ) -> Result<(LayerSliderMode, String, String), SliceError> {
        let mode = self.plate_slider_mode(plate)?;
        let composition = request.composition();
        let request = ProfileSliceRequest {
            plate: None,
            placement: crate::Placement::None,
            ..request.request()
        };
        if crate::profiles::entry::uses_project_selection(request.selection_json)? {
            return Ok((
                mode,
                override_or(
                    request.overrides.scalar("template_custom_gcode"),
                    &self
                        .project
                        .settings()
                        .printer
                        .gcode
                        .template_custom_gcode
                        .0,
                ),
                override_or(
                    request.overrides.scalar("machine_pause_gcode"),
                    &self.project.settings().printer.gcode.machine_pause_gcode.0,
                ),
            ));
        }
        let model = crate::Project::from_stl_objects(request.filename, Vec::new());
        let (template, pause) = crate::profiles::with_edited_profile_source(
            crate::project_slice::ProjectInput::Model(&model, 1),
            (request, composition),
            &super::NO_EDITS,
            |source| {
                let project = crate::project_slice::load_profile_project(&source)?;
                let gcode = &project.settings().printer.gcode;
                Ok((
                    gcode.template_custom_gcode.0.clone(),
                    gcode.machine_pause_gcode.0.clone(),
                ))
            },
        )?;
        Ok((mode, template, pause))
    }

    /// The slider's pause and template scripts from the project's settings with `overrides`.
    pub fn plate_slider_gcodes_with_overrides(
        &self,
        plate: usize,
        overrides: &ConfigOverrides,
    ) -> Result<(LayerSliderMode, String, String), SliceError> {
        let mode = self.plate_slider_mode(plate)?;
        let gcode = &self.project.settings().printer.gcode;
        Ok((
            mode,
            override_or(
                overrides.scalar("template_custom_gcode"),
                &gcode.template_custom_gcode.0,
            ),
            override_or(
                overrides.scalar("machine_pause_gcode"),
                &gcode.machine_pause_gcode.0,
            ),
        ))
    }

    /// `PartPlate::get_extruders_without_support` (`PartPlate.cpp:3432-3449`)
    /// without its custom G-codes: the filament of every printing volume
    /// (`ModelVolume::get_extruders`, `Model.cpp:2723-2752`) of the objects
    /// with an instance on the plate, sorted and deduplicated. Painted
    /// segmentation filaments are not included: this build has no painting.
    fn plate_filaments(&self, plate: usize) -> BTreeSet<i32> {
        let objects: BTreeSet<usize> = self.plates.plates[plate]
            .instances
            .iter()
            .map(|&(object, _)| object)
            .collect();
        objects
            .into_iter()
            .filter_map(|index| self.project.objects().get(index))
            .flat_map(|object| {
                object
                    .volumes()
                    .iter()
                    .filter(|volume| {
                        matches!(
                            volume.volume_type(),
                            ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier
                        )
                    })
                    .map(|volume| volume.effective_filament(object))
            })
            .filter(|&filament| filament > 0)
            .collect()
    }

    /// The 0-based plate's `CustomGCode::Info`, empty where it has no entry
    /// (`Model::get_curr_plate_custom_gcodes`, `Model.hpp:1565-1570`).
    pub fn plate_custom_gcodes(&self, plate: usize) -> Result<CustomGCodeInfo, SliceError> {
        self.plate_index(plate).map(|index| {
            self.project
                .plates_custom_gcodes()
                .get(&index)
                .cloned()
                .unwrap_or_default()
        })
    }

    /// `model.plates_custom_gcodes[model.curr_plate_index] = GetTicksValues()`
    /// (`:8200`). A set with no tick keeps the plate's entry, as the slider's
    /// own set does (`GetTicksValues`, `IMSlider.cpp:255-270`).
    pub fn set_plate_custom_gcodes(
        &mut self,
        plate: usize,
        info: CustomGCodeInfo,
    ) -> Result<(), SliceError> {
        let index = self.plate_index(plate)?;
        self.project.set_plate_custom_gcodes(index, info);
        Ok(())
    }

    /// The plate's key in `plates_custom_gcodes`; upstream's `get_plate`
    /// returns null past the list.
    fn plate_index(&self, plate: usize) -> Result<i32, SliceError> {
        if plate >= self.plates.plates.len() {
            return Err(SliceError::InvalidInput(format!(
                "there is no plate {plate}"
            )));
        }
        Ok(plate as i32)
    }
}

fn override_or(override_value: Option<&str>, current: &str) -> String {
    override_value.unwrap_or(current).to_owned()
}
