use super::EmitState;

impl EmitState {
    /// `nozzle_id_for_gcode_placeholder` (`GCode.cpp:241-247`).
    pub(in crate::project_slice::gcode_emit) fn nozzle_id_for_layer(
        &self,
        filament: usize,
        extruder_id: i64,
        layer_id: i32,
    ) -> i64 {
        if let Some(group) = &self.layered_group {
            return group
                .nozzle_for_filament(filament, layer_id)
                .map_or(-1, |nozzle| nozzle.group_id as i64);
        }
        extruder_id
    }

    /// `first_nozzle_id_for_gcode_placeholder` (`GCode.cpp:267-275`).
    pub(in crate::project_slice::gcode_emit) fn first_nozzle_id(
        &self,
        filament: usize,
        extruder_id: i64,
    ) -> i64 {
        if let Some(group) = &self.layered_group {
            return group
                .first_nozzle_for_filament(filament)
                .map_or(-1, |nozzle| nozzle.group_id as i64);
        }
        extruder_id
    }

    /// `hotend_id_for_gcode_placeholder` (`GCode.cpp:229-239`).
    pub(in crate::project_slice::gcode_emit) fn hotend_id_for_layer(
        &self,
        is_bbl: bool,
        filament: usize,
        extruder_id: i64,
        layer_id: i32,
    ) -> i32 {
        if !is_bbl {
            return extruder_id as i32;
        }
        if let Some(group) = &self.layered_group
            && group.is_dynamic()
        {
            return group
                .nozzle_for_filament(filament, layer_id)
                .map_or(-1, |nozzle| nozzle.group_id as i32);
        }
        -1
    }

    pub(in crate::project_slice::gcode_emit) fn placeholder_nozzle_id(
        &self,
        filament: usize,
        layer_id: i32,
    ) -> i64 {
        if self.layered_group.is_some() {
            self.nozzle_id_for_layer(
                filament,
                self.initial_filaments.extruder_id(filament),
                layer_id,
            )
        } else {
            self.initial_filaments.nozzle_id(filament)
        }
    }

    pub(in crate::project_slice::gcode_emit) fn placeholder_first_nozzle_id(
        &self,
        filament: usize,
    ) -> i64 {
        if self.layered_group.is_some() {
            self.first_nozzle_id(filament, self.initial_filaments.extruder_id(filament))
        } else {
            self.initial_filaments.nozzle_id(filament)
        }
    }

    pub(in crate::project_slice::gcode_emit) fn placeholder_hotend_id(
        &self,
        is_bbl: bool,
        filament: usize,
        layer_id: i32,
    ) -> i32 {
        let extruder_id = self.initial_filaments.extruder_id(filament);
        self.hotend_id_for_layer(is_bbl, filament, extruder_id, layer_id)
    }

    /// `get_extruder_id(writer().filament()->id())` (`GCode.cpp:7517,8219,9979`):
    /// the photo-head checks ignore the layer's map.
    pub(in crate::project_slice::gcode_emit) fn print_wide_head(&self) -> usize {
        self.initial_filaments
            .extruder_id(self.extruders.active_id()) as usize
    }

    /// `GCode::update_layer_related_config` (`GCode.cpp:10900-10918`).
    pub(in crate::project_slice::gcode_emit) fn install_layer_heads(&mut self) {
        if let Some(group) = &self.layered_group {
            let layer_id = i32::try_from(self.layer_chunk_index).unwrap_or(i32::MAX);
            self.installed_layer_heads = Some(layer_id);
            self.extruders.install_layer_heads(
                group,
                layer_id,
                &mut self.extruder,
                self.options.single_extruder_multi_material,
            );
        }
    }
}
