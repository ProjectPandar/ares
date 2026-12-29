//! `normalize_filament_values_to_variants` (`PrintConfig.cpp:11431-11457`).

use super::{ProjectSettingsRaw, RawConfigValue};
use crate::SliceError;

/// Which upstream self-index regeneration rule a load site ports.
#[derive(Clone, Copy)]
pub(crate) enum SelfIndexRule {
    /// CLI refresh (`OrcaSlicer.cpp:3516-3548`): four range terms.
    Refresh,
    /// 3MF config load (`PresetBundle.cpp:6232-6237`): size only.
    PresetBundleLoad,
}
impl ProjectSettingsRaw {
    /// A per-variant filament option stored once per filament, or once for all of them, is laid
    /// out one value per filament variant of `filament_self_index`.
    pub(crate) fn normalize_filament_values_to_variants(&mut self) {
        let Some(RawConfigValue::List(self_index)) = self.0.get("filament_self_index") else {
            return;
        };
        let Some(ids) = self_index
            .iter()
            .map(|id| id.token()?.parse::<i32>().ok())
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        let Some(&filament_count) = ids.iter().max() else {
            return;
        };
        if filament_count <= 0 || filament_count as usize >= ids.len() {
            return;
        }
        let filament_count = filament_count as usize;
        for key in crate::filament_options_with_variant() {
            let Some(RawConfigValue::List(values)) = self.0.get_mut(*key) else {
                continue;
            };
            if values.len() != filament_count && values.len() != 1 {
                continue;
            }
            // `map_variant_indices` (`PrintConfig.cpp:817-831`): a variant takes its filament's
            // value, a single source its only value; an id outside the filaments reads the
            // first value through `get_at`.
            let single = values.len() == 1;
            *values = ids
                .iter()
                .map(|&id| {
                    let index = usize::try_from(id - 1)
                        .ok()
                        .filter(|&index| !single && index < filament_count)
                        .unwrap_or(0);
                    values[index].clone()
                })
                .collect();
        }
    }
    /// `PrintConfig.cpp:11467-11480` (v2.5.5): name the `filament_extruder_variant` column of every
    /// filament when `filament_self_index` numbers one column per filament.
    pub(crate) fn ensure_filament_variant_columns(&mut self, filament_count: usize) {
        let Some(RawConfigValue::List(columns)) = self.get("filament_self_index") else {
            return;
        };
        if columns.len() != filament_count {
            return;
        }
        let one_per_filament = columns.iter().enumerate().all(|(index, value)| {
            value.token().and_then(|token| token.parse::<i64>().ok()) == Some(index as i64 + 1)
        });
        if !one_per_filament {
            return;
        }
        let standard = RawConfigValue::Text("Direct Drive Standard".to_owned());
        match self.get_mut("filament_extruder_variant") {
            Some(RawConfigValue::List(variants)) => {
                if variants.len() < filament_count {
                    variants.resize(filament_count, standard);
                }
            }
            None => {
                self.insert(
                    "filament_extruder_variant".to_owned(),
                    RawConfigValue::List(vec![standard; filament_count]),
                );
            }
            Some(_) => {}
        }
    }
    /// `OrcaSlicer.cpp:4250-4259`: the CLI completes the config with the full print config
    /// defaults, then lays the per-variant filament options out again. A composed
    /// filament preset instead contributes its bundle defaults, whose nullable
    /// override keys are nil (`PresetBundle.cpp:508-518`); absent vectors are
    /// materialized only from such a composed preset, never from registry
    /// defaults alone.
    pub(crate) fn complete_filament_variant_defaults(
        &mut self,
        composed: bool,
    ) -> Result<(), SliceError> {
        for key in crate::filament_options_with_variant() {
            if self.0.contains_key(*key) {
                continue;
            }
            if !crate::option_definition(key)
                .is_some_and(|definition| definition.full_config_default)
            {
                continue;
            }
            let Some(value) = completion_value(key, composed)? else {
                continue;
            };
            self.0.insert((*key).to_owned(), value);
        }
        self.normalize_filament_values_to_variants();
        Ok(())
    }
    /// Applied-config completion at the project load boundary. Present
    /// vectors were sized when the defaults-loaded config was composed
    /// (`Preset.cpp:568-592`); absent vectors are materialized only from
    /// composed filament presets, never from registry defaults alone, and
    /// arrive through the per-slot preset overlay, not at this boundary.
    /// This boundary sizes the self index and the settings id list and
    /// lays the per-variant values out. The `filament_self_index` rule is
    /// per call site: see `SelfIndexRule`.
    pub(crate) fn normalize_preset_filament_config(
        &mut self,
        self_index_rule: SelfIndexRule,
    ) -> Result<(), SliceError> {
        if matches!(
            self.get("filament_self_index"),
            Some(RawConfigValue::List(values)) if values.is_empty()
        ) {
            return Ok(());
        }
        let diameter_count = self.decoded_vector_len("filament_diameter");
        if diameter_count == 0 || self.get("filament_diameter").is_none() {
            return Ok(());
        }
        let count = match self_index_rule {
            // `OrcaSlicer.cpp:1823,1893,3516-3548`: CLI refresh counts authored
            // `filament_settings_id` slots rather than `filament_diameter`.
            SelfIndexRule::Refresh => {
                let authored = self.decoded_vector_len("filament_settings_id");
                if authored > 0 {
                    authored
                } else {
                    diameter_count
                }
            }
            SelfIndexRule::PresetBundleLoad => diameter_count,
        };
        match self_index_rule {
            SelfIndexRule::Refresh => self.resize_refreshed_self_index(count),
            SelfIndexRule::PresetBundleLoad => self.resize_loaded_self_index(count),
        }
        // `Preset::normalize` sizes a preset's own settings-id list to its
        // diameter count (`Preset.cpp:592-598`). A loaded project keeps the
        // authored list: the CLI takes `filament_count` from
        // `current_filaments_name.size()` (`OrcaSlicer.cpp:1823,1893`) and
        // only copies it for validation (`PresetBundle.cpp:3127,3140`).
        if matches!(self_index_rule, SelfIndexRule::Refresh)
            && let Some(RawConfigValue::List(values)) = self.get("filament_settings_id").cloned()
        {
            let mut values = values;
            values.resize(count, RawConfigValue::Text(String::new()));
            self.insert(
                "filament_settings_id".to_owned(),
                RawConfigValue::List(values),
            );
        }
        if matches!(self_index_rule, SelfIndexRule::Refresh) {
            self.ensure_filament_variant_columns(count);
        }
        self.normalize_filament_values_to_variants();
        Ok(())
    }
    /// `OrcaSlicer.cpp:3516-3548` regenerates an absent or out-of-range
    /// `filament_self_index` at the composed filament count before the
    /// variant mapping at `:3836-3847` rewrites a present one.
    pub(crate) fn resize_refreshed_self_index(&mut self, count: usize) {
        let (max_self_index, min_self_index, present) = self
            .get("filament_self_index")
            .map_or((0, 1, false), self_index_bounds);
        let length = self
            .get("filament_self_index")
            .map_or(0, RawConfigValue::len);
        let count_i64 = count as i64;
        let regenerated = !present
            || max_self_index > count_i64
            || min_self_index < 1
            || max_self_index < count_i64
            || length < count;
        if regenerated {
            let indices = (1..=count)
                .map(|index| index.to_string())
                .collect::<Vec<_>>();
            self.insert_strings("filament_self_index", &indices);
        }
        // OrcaSlicer.cpp:3836-3846: when `filament_extruder_variant` is present
        // and no filament slots exist (`filament_count == 0`), the trailing resize
        // fills every variant entry with 1.
        if count == 0 && self.get("filament_extruder_variant").is_some() {
            let variant_count = self.decoded_vector_len("filament_extruder_variant");
            let indices = vec!["1".to_owned(); variant_count];
            self.insert_strings("filament_self_index", &indices);
        }
    }
    /// `OrcaSlicer.cpp:3541-3546,3836-3839`: without filaments `--uptodate` empties the
    /// index, then gives every stored variant the first filament.
    pub(crate) fn index_variants_without_filaments(&mut self) {
        let variants = self.decoded_vector_len("filament_extruder_variant");
        self.insert_strings("filament_self_index", &vec!["1".to_owned(); variants]);
    }
    /// `PresetBundle::load_config_file_config` (`PresetBundle.cpp:6230-6237`):
    /// regenerate a stored index whose size is below the filament count,
    /// assigning `1..=num_filaments`. An absent index stays absent here so the
    /// full-config default completion keeps its single default entry `1`
    /// (`PrintConfig.cpp:6439-6443`, `OrcaSlicer.cpp:4250-4259`).
    fn resize_loaded_self_index(&mut self, count: usize) {
        if self.get("filament_self_index").is_none() {
            return;
        }
        if self.decoded_vector_len("filament_self_index") < count {
            let indices = (1..=count)
                .map(|index| index.to_string())
                .collect::<Vec<_>>();
            self.insert_strings("filament_self_index", &indices);
        }
    }
    /// `OrcaSlicer.cpp:3855-3862`: grow a missing or short `filament_colour`
    /// palette to the authored filament count (`filament_settings_id` length,
    /// `:1823`, `:1893`). An absent key materializes the definition default
    /// through `option(key, true)` (`Config.cpp:1725-1745`), one `#F2754E`
    /// entry (`PrintConfig.cpp:3061-3066`); a present-but-empty key stays
    /// empty, so the fill alone sizes it. Fill entries are `#FFFFFF`.
    /// Existing entries and the default are read through the same decoder
    /// `decoded_vector_len` uses, so growth and counting agree. The CLI
    /// direct-load route calls this; the profile normalization shared with
    /// the GUI composition does not, because there the selection already
    /// sized the palette and the flush matrix to the selected presets
    /// (`PresetBundle.cpp:3914-4003,8598-8669`).
    pub(crate) fn grow_filament_colour_palette(&mut self) -> Result<(), SliceError> {
        let filament_count = self.decoded_vector_len("filament_settings_id");
        if filament_count == 0 || self.decoded_vector_len("filament_colour") >= filament_count {
            return Ok(());
        }
        // Record the growth for the flush-matrix rebuild gate
        // (OrcaSlicer.cpp:3855-3862 sets filament_colors_grown here);
        // the padded palette alone would hide it from prepare_palette.
        self.note_palette_grown();
        let definition = crate::option_definition("filament_colour")
            .expect("filament_colour has a definition default");
        let mut values = match self.get("filament_colour") {
            None => Self::decoded_colours(definition.default_wire_value)?,
            Some(value) => Self::colours(value)?,
        };
        values.resize(filament_count, "#FFFFFF".to_owned());
        self.insert_strings("filament_colour", &values);
        Ok(())
    }

    /// `OrcaSlicer.cpp:3850-3923`: the colours of the command line replace the
    /// palette entry by entry. An empty one keeps the palette's colour, and those
    /// past the palette are dropped. A palette that is missing with no filament to
    /// size it takes the list as it is (`:3866,4168`).
    pub(crate) fn merge_filament_colours(&mut self, colours: &[String]) -> Result<(), SliceError> {
        let had_palette = self.contains_key("filament_colour");
        self.grow_filament_colour_palette()?;
        if !had_palette && !self.palette_grown() {
            self.note_cli_palette_only();
        }
        let palette = match self.get("filament_colour") {
            None => colours.to_vec(),
            Some(value) => {
                let mut palette = Self::colours(value)?;
                let merged = palette.iter_mut().zip(colours);
                for (slot, colour) in merged.filter(|(_, colour)| !colour.is_empty()) {
                    slot.clone_from(colour);
                }
                palette
            }
        };
        self.insert_strings("filament_colour", &palette);
        Ok(())
    }

    fn colours(value: &RawConfigValue) -> Result<Vec<String>, SliceError> {
        match value {
            RawConfigValue::Text(token) => Self::decoded_colours(token),
            value => Self::colour_tokens(value),
        }
    }

    fn decoded_colours(token: &str) -> Result<Vec<String>, SliceError> {
        let decoded =
            crate::options::json_deserialize::decode(crate::OptionValueKind::Strings, token)
                .map_err(SliceError::InvalidInput)?;
        Self::colour_tokens(&decoded)
    }

    fn colour_tokens(value: &RawConfigValue) -> Result<Vec<String>, SliceError> {
        (0..value.len())
            .map(|index| {
                value
                    .element(index)
                    .and_then(RawConfigValue::token)
                    .ok_or_else(|| {
                        SliceError::InvalidInput(
                            "filament_colour entry has no colour token".to_owned(),
                        )
                    })
            })
            .collect()
    }

    pub(crate) fn decoded_vector_len(&self, key: &str) -> usize {
        let Some(value) = self.get(key) else {
            return 0;
        };
        match value {
            RawConfigValue::List(values) => values.len(),
            RawConfigValue::Text(token) => {
                let definition = crate::option_definition(key);
                definition
                    .and_then(|definition| {
                        crate::options::json_deserialize::decode(definition.kind, token).ok()
                    })
                    .map_or(1, |decoded| decoded.len())
            }
            _ => value.len(),
        }
    }

    /// Builds the typed-build raw map in upstream order
    /// (`OrcaSlicer.cpp:4168,4226`): clone this documents raw before the
    /// recording override apply, complete missing defaults and insert the
    /// override entries on the clone, run the caller's post-processing on
    /// both maps, and copy the recorded dirty columns and the merged palette
    /// (`:3866-3923`) into the clone.
    /// Upstream records `different_settings_to_system` into
    /// `m_print_config` itself (`OrcaSlicer.cpp:4170-4223`), the single
    /// map later serialized; Ares keeps the documents raw separate from
    /// the typed-build clone, so the copy mirrors that one map. Runs
    /// identically with empty overrides. The merged values are never laid
    /// out per variant again (`PrintConfig.cpp:10099` is load-time only).
    pub(crate) fn materialize_with_overrides(
        &mut self,
        overrides: &crate::ConfigOverrides,
        post: impl Fn(&mut Self) -> Result<(), SliceError>,
    ) -> Result<Self, SliceError> {
        let mut materialized = self.clone();
        materialized.complete_filament_variant_defaults(false)?;
        for (key, value) in overrides.raw_entries() {
            materialized.insert(key.clone(), value);
        }
        overrides.apply(self)?;
        post(self)?;
        post(&mut materialized)?;
        for key in ["different_settings_to_system", "filament_colour"] {
            if let Some(value) = self.get(key) {
                materialized.insert(key.to_owned(), value.clone());
            }
        }
        Ok(materialized)
    }
}

/// The value an absent variant vector is completed with: the composed
/// preset's bundle default, or the full-config default when no filament
/// preset was composed.
fn completion_value(key: &str, composed: bool) -> Result<Option<RawConfigValue>, SliceError> {
    if composed {
        // PresetBundle.cpp:508-518 nils nullable filament override defaults.
        let value = crate::profiles::filament_preset_default_value(key)?
            .ok_or_else(|| SliceError::InvalidInput(format!("missing preset default for {key}")))?;
        return Ok(Some(value));
    }
    crate::profiles::full_config_value(key)
}

fn self_index_bounds(value: &RawConfigValue) -> (i64, i64, bool) {
    let parsed = (0..value.len()).map(|index| {
        value
            .element(index)
            .and_then(RawConfigValue::token)
            .and_then(|token| token.parse::<i64>().ok())
    });
    let mut max_self_index = 0_i64;
    let mut min_self_index = 1_i64;
    let mut present = true;
    for slot in parsed {
        match slot {
            Some(slot) => {
                max_self_index = max_self_index.max(slot);
                min_self_index = min_self_index.min(slot);
            }
            None => present = false,
        }
    }
    (max_self_index, min_self_index, present)
}
