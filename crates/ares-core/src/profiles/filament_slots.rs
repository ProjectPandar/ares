use serde::{Deserialize, Serialize};

/// Selection and project flush data updated by `PresetBundle::update_multi_material_filament_presets`
/// (40ecc66f7, PresetBundle.cpp:8598-8671). Matrices are contiguous per nozzle.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct FilamentSlotState {
    pub filaments: Vec<String>,
    pub flush_multiplier: Vec<f64>,
    pub flush_volumes_vector: Vec<f64>,
    pub flush_volumes_matrix: Vec<f64>,
    pub filament_colour: Vec<String>,
    pub filament_multi_colour: Vec<String>,
    pub filament_colour_type: Vec<String>,
    pub filament_map: Vec<i32>,
    pub filament_nozzle_map: Vec<i32>,
    pub filament_volume_map: Vec<i32>,
    #[serde(flatten)]
    pub mixed: MixedSlots,
}

/// `filament_is_mixed` and the `filament_mixed_*` options by slot, which `export_selections` stores
/// beside the filament list (v2.5.5, PresetBundle.cpp:4527-4560); empty without a mixed slot.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct MixedSlots {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub filament_is_mixed: Vec<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub filament_mixed_components: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub filament_mixed_sublayer_ratios: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub filament_mixed_gradient: Vec<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub filament_mixed_gradient_range: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub filament_mixed_gradient_curve: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub filament_mixed_gradient_per_part: Vec<bool>,
}

impl Default for FilamentSlotState {
    fn default() -> Self {
        Self {
            filaments: Vec::new(),
            // PrintConfig.cpp:8291: the initial nozzle starts with the project default.
            flush_multiplier: vec![0.3],
            flush_volumes_vector: vec![140.0, 140.0],
            flush_volumes_matrix: vec![0.0],
            filament_colour: vec!["#F2754E".to_owned()],
            filament_multi_colour: vec![String::new()],
            filament_colour_type: vec!["1".to_owned()],
            filament_map: vec![1],
            filament_nozzle_map: vec![0],
            filament_volume_map: vec![0],
            mixed: MixedSlots::default(),
        }
    }
}

impl FilamentSlotState {
    pub(super) fn normalize(
        &mut self,
        minimum: usize,
        nozzles: usize,
        first_visible: &str,
    ) -> Result<(), crate::SliceError> {
        if minimum == 0 {
            return Ok(());
        }
        let count = self.filaments.len().max(minimum);
        self.resize_flush(count, nozzles, Some)?;
        if self.filaments.len() < minimum {
            let last = self
                .filaments
                .last()
                .map(String::as_str)
                .unwrap_or(first_visible)
                .to_owned();
            self.filaments.resize(minimum, last);
        }
        // `PresetBundle::set_num_filaments` (PresetBundle.cpp:4349,4355) resizes the
        // colour arrays through `ConfigOptionVector::resize` (Config.hpp:687-715),
        // which duplicates the first entry; an empty vector has no entry to
        // duplicate and is an error there (Config.hpp:698-700).
        if self.filament_colour.len() < count {
            let colour = self.filament_colour.first().cloned().ok_or_else(|| {
                crate::SliceError::InvalidInput("filament_colour is empty".to_owned())
            })?;
            let colour_type = self.filament_colour_type.first().cloned().ok_or_else(|| {
                crate::SliceError::InvalidInput("filament_colour_type is empty".to_owned())
            })?;
            self.filament_colour.resize(count, colour);
            self.filament_multi_colour.clone_from(&self.filament_colour);
            self.filament_colour_type.resize(count, colour_type);
            self.filament_map.resize(count, 1);
            self.filament_nozzle_map.resize(count, 0);
            self.filament_volume_map.resize(count, 0);
        }
        Ok(())
    }

    pub(crate) fn resize_flush(
        &mut self,
        count: usize,
        nozzles: usize,
        old_index: impl Fn(usize) -> Option<usize>,
    ) -> Result<(), crate::SliceError> {
        let old_nozzles = self.flush_multiplier.len();
        if old_nozzles == 0 || !self.flush_volumes_vector.len().is_multiple_of(2) {
            return Err(crate::SliceError::InvalidInput(
                "flush multipliers must be nonempty and flush volumes must be load/unload pairs"
                    .to_owned(),
            ));
        }
        let old_count = (self.flush_volumes_matrix.len() / old_nozzles).isqrt();
        if old_count * old_count * old_nozzles != self.flush_volumes_matrix.len() {
            return Err(crate::SliceError::InvalidInput(
                "flush matrix must contain one square matrix per nozzle".to_owned(),
            ));
        }
        self.flush_multiplier.resize(nozzles, 1.0);
        if self.flush_volumes_matrix.len() == count * count * nozzles {
            return Ok(());
        }
        while self.flush_volumes_vector.len() < 2 * count {
            let load = self.flush_volumes_vector.first().copied().unwrap_or(140.0);
            let unload = self.flush_volumes_vector.get(1).copied().unwrap_or(140.0);
            self.flush_volumes_vector.extend([load, unload]);
        }
        self.flush_volumes_vector.truncate(2 * count);
        let mut matrix = vec![0.0; count * count * nozzles];
        for (from, to, nozzle) in (0..count).flat_map(|from| {
            (0..count).flat_map(move |to| (0..nozzles).map(move |nozzle| (from, to, nozzle)))
        }) {
            matrix[nozzle * count * count + from * count + to] =
                match (old_index(from), old_index(to)) {
                    (Some(i), Some(j))
                        if i < old_count && j < old_count && nozzle < old_nozzles =>
                    {
                        self.flush_volumes_matrix
                            [nozzle * old_count * old_count + i * old_count + j]
                    }
                    _ if from == to => 0.0,
                    _ => {
                        self.flush_volumes_vector[2 * from] + self.flush_volumes_vector[2 * to + 1]
                    }
                };
        }
        self.flush_volumes_matrix = matrix;
        Ok(())
    }
}
