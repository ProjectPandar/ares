use super::Project;
use crate::plater::{NewSlot, SlotChange, SlotEdit};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{FilamentSlot, FilamentSlotState, SliceError};

const MIXED_FIELDS: [(&str, &str); 7] = [
    ("filament_is_mixed", "0"),
    ("filament_mixed_components", ""),
    ("filament_mixed_sublayer_ratios", ""),
    ("filament_mixed_gradient", "0"),
    ("filament_mixed_gradient_range", ""),
    ("filament_mixed_gradient_curve", ""),
    ("filament_mixed_gradient_per_part", "0"),
];
const MAP_FIELDS: [(&str, &str); 3] = [
    ("filament_map", "1"),
    ("filament_nozzle_map", "0"),
    ("filament_volume_map", "0"),
];

pub(super) fn set_values(raw: &mut ProjectSettingsRaw, key: &str, values: Vec<RawConfigValue>) {
    raw.insert(key.to_owned(), RawConfigValue::List(values));
}

pub(super) fn text(value: impl ToString) -> RawConfigValue {
    RawConfigValue::Text(value.to_string())
}

impl Project {
    pub(crate) fn replay_slot_options(&mut self, edits: &[SlotEdit]) -> Result<(), SliceError> {
        for edit in edits {
            match edit {
                SlotEdit::Slots(change) => self.apply_slot_options(*change)?,
                SlotEdit::SlotsWithColour(change, colour) => {
                    self.apply_slot_options_with_colour(*change, Some(colour))?
                }
                SlotEdit::Colour(colour, recalculate) => {
                    self.apply_slot_colour(colour, *recalculate)?
                }
                SlotEdit::Mixed(edit) => self.apply_mixed_edit(*edit)?,
                SlotEdit::Flush(edit) => self.apply_flush_edit(edit)?,
                SlotEdit::Recalculate(slot) => self.recalculate_flush(*slot),
                SlotEdit::NozzleFlush {
                    matrix,
                    volume_types,
                } => self.apply_flush_matrix(matrix.clone(), volume_types.clone())?,
            }
        }
        Ok(())
    }

    /// After replaying slot edits over an explicit preset selection, join the chosen filaments'
    /// `filament_dev_*` vectors once for the final slot names (`set_filament_dev_options`,
    /// `PrintConfig.cpp:11481-11514`).
    pub(crate) fn compose_selected_filament_device_options(
        &mut self,
        selected_names: &[String],
        selected_configs: &[ProjectSettingsRaw],
    ) -> Result<(), SliceError> {
        let by_name: std::collections::BTreeMap<&str, &ProjectSettingsRaw> = selected_names
            .iter()
            .map(String::as_str)
            .zip(selected_configs)
            .collect();
        let final_names = match self
            .documents
            .project_settings_raw
            .get("filament_settings_id")
        {
            Some(RawConfigValue::List(values)) => values
                .iter()
                .filter_map(RawConfigValue::token)
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        let Some(configs) = final_names
            .iter()
            .map(|name| by_name.get(name.as_str()).copied())
            .collect::<Option<Vec<_>>>()
        else {
            return Ok(());
        };
        let mut raw = self.documents.project_settings_raw.clone();
        crate::profiles::set_filament_dev_options(&mut raw, configs.into_iter().map(Some), None)?;
        self.refresh_slot_settings(&raw)?;
        self.documents.project_settings_raw = raw;
        Ok(())
    }

    pub(crate) fn apply_slot_options(&mut self, change: SlotChange) -> Result<(), SliceError> {
        self.apply_slot_options_with_colour(change, None)
    }

    pub(crate) fn apply_slot_options_with_colour(
        &mut self,
        change: SlotChange,
        inserted_colour: Option<&str>,
    ) -> Result<(), SliceError> {
        let slots = self.filament_slots();
        let last = match change {
            SlotChange::Insert { .. } => slots.len() + 1,
            SlotChange::Remove { .. } => slots.len(),
        };
        if change.at() as usize > last {
            return Err(SliceError::InvalidInput(
                "The filament slot edits do not fit the selected presets".into(),
            ));
        }
        let count = match change {
            SlotChange::Insert { .. } => slots.len() + 1,
            SlotChange::Remove { .. } => slots.len() - 1,
        };
        let mut raw = self.documents.project_settings_raw.clone();
        let nozzles = raw
            .get("nozzle_diameter")
            .map_or(1, RawConfigValue::len)
            .max(1);
        let print = &self.settings.project.print;
        let mut flush = FilamentSlotState {
            flush_multiplier: print
                .flush_multiplier
                .0
                .iter()
                .map(|value| value.0)
                .collect(),
            flush_volumes_vector: print
                .flush_volumes_vector
                .0
                .iter()
                .map(|value| value.0)
                .collect(),
            flush_volumes_matrix: print.flush_volumes_matrix.0.clone(),
            ..Default::default()
        };
        if let SlotChange::Insert { at, .. } = change {
            let first = flush
                .flush_volumes_vector
                .first_chunk::<2>()
                .copied()
                .unwrap_or([140.0; 2]);
            let pairs = &mut flush.flush_volumes_vector;
            if pairs.len() == 2 * slots.len() {
                let index = 2 * (at as usize - 1);
                pairs.splice(index..index, first);
            }
        }
        flush.resize_flush(count, nozzles, |index| change.previous_index(index))?;
        for (key, values) in [
            ("flush_multiplier", flush.flush_multiplier),
            ("flush_volumes_vector", flush.flush_volumes_vector),
            ("flush_volumes_matrix", flush.flush_volumes_matrix),
        ] {
            set_values(&mut raw, key, values.into_iter().map(text).collect());
        }
        let source = change
            .inserted()
            .and_then(|slot| slot.source(slots.len(), |index| slots[index].is_mixed));
        let names = (0..count)
            .map(|index| {
                change
                    .previous_index(index)
                    .or(source)
                    .map_or("", |old| slots[old].preset.as_str())
            })
            .collect::<Vec<_>>();
        set_values(
            &mut raw,
            "filament_settings_id",
            names.iter().map(text).collect(),
        );
        resize_option_vectors(&mut raw, (&slots, count), change, inserted_colour);
        if let Some(selection) = self.preset_selection() {
            selection.compose_filament_device_options(&mut raw, &names)?;
        }
        for key in ["support_filament", "support_interface_filament"] {
            let Some(slot) = raw
                .get(key)
                .and_then(RawConfigValue::token)
                .and_then(|value| value.parse::<i32>().ok())
            else {
                continue;
            };
            if let Some(new) = change.surviving(slot) {
                raw.insert(key.to_owned(), text(new));
            } else {
                raw.remove(key);
            }
        }
        crate::options::clamp_raw_filament_selectors(&mut raw, count);
        if let Some(selection) = self.documents.preset_selection.as_mut() {
            std::sync::Arc::make_mut(selection).sync_filament_selectors(&raw);
        }
        self.refresh_slot_settings(&raw)?;
        // No auto_calc_flushing_volumes runs for a mixed slot (`Plater.cpp:5042-5139`).
        if let SlotChange::Insert {
            at,
            slot: NewSlot::Physical(_),
            ..
        } = change
        {
            let mixed: Vec<_> = (0..count)
                .map(|index| {
                    change
                        .previous_index(index)
                        .is_some_and(|old| slots[old].is_mixed)
                })
                .collect();
            crate::options::flush_matrix::initialize_slot(
                &mut self.settings,
                &raw,
                at as usize - 1,
                &mixed,
            );
            self.store_flush_matrix(&mut raw);
        }
        self.documents.project_settings_raw = raw;
        Ok(())
    }
}

fn resize_option_vectors(
    raw: &mut ProjectSettingsRaw,
    (slots, count): (&[FilamentSlot], usize),
    change: SlotChange,
    inserted_colour: Option<&str>,
) {
    let inserted = change.inserted();
    let colour = inserted
        .map(|slot| match (slot, inserted_colour) {
            (NewSlot::Physical(_), Some(colour)) => colour.to_owned(),
            _ => slot.colour(slots),
        })
        .unwrap_or_default();
    let colours: Vec<_> = (0..count)
        .map(|index| match change.previous_index(index) {
            Some(old) => text(&slots[old].colour),
            None => text(&colour),
        })
        .collect();
    for (key, default) in MAP_FIELDS
        .into_iter()
        .chain(MIXED_FIELDS)
        .chain([("filament_multi_colour", ""), ("filament_colour_type", "1")])
    {
        let original = raw.get(key);
        let values = (0..count)
            .map(|index| {
                let old = change.previous_index(index);
                if key == "filament_multi_colour" && matches!(change, SlotChange::Insert { .. }) {
                    return colours[index].clone();
                }
                let value = old
                    .and_then(|old| original?.element(old))
                    .cloned()
                    .unwrap_or_else(|| {
                        let mixed = inserted.and_then(|slot| slot.mixed_value(key));
                        mixed.map_or_else(|| text(default), text)
                    });
                if key == "filament_mixed_components"
                    && matches!(change, SlotChange::Remove { .. })
                    && let RawConfigValue::Text(components) = &value
                    && !components.is_empty()
                {
                    return remap_mixed_components(components, change);
                }
                value
            })
            .collect();
        set_values(raw, key, values);
    }
    resize_preset_vectors(raw, (slots, count), change);
    set_values(raw, "filament_colour", colours);
}

fn remap_mixed_components(components: &str, change: SlotChange) -> RawConfigValue {
    text(
        components
            .split(',')
            .map(|item| {
                item.trim()
                    .parse::<i32>()
                    .map(|slot| change.surviving(slot).unwrap_or(0).to_string())
                    .unwrap_or_else(|_| item.to_owned())
            })
            .collect::<Vec<_>>()
            .join(","),
    )
}

// PresetBundle.cpp:5621–5774 concatenates filament preset vectors in slot order.
// Expanded filament options follow the variants of each slot, not the slot count.
fn resize_preset_vectors(
    raw: &mut ProjectSettingsRaw,
    (slots, count): (&[FilamentSlot], usize),
    change: SlotChange,
) {
    use crate::{ProfileKind, profiles::preset_owns_option};

    let old_count = slots.len();
    let source = change
        .inserted()
        .and_then(|slot| slot.source(old_count, |index| slots[index].is_mixed));
    let previous = |index| change.previous_index(index).or(source);
    let mut groups = vec![Vec::new(); old_count];
    let mut variant_count = 0;
    if let Some(RawConfigValue::List(ids)) = raw.get("filament_self_index") {
        variant_count = ids.len();
        for (variant, id) in ids.iter().enumerate() {
            if let Some(slot) = id.token().and_then(|token| token.parse::<usize>().ok())
                && (1..=old_count).contains(&slot)
            {
                groups[slot - 1].push(variant);
            }
        }
    }
    let has_groups = old_count != 0 && groups.iter().all(|group| !group.is_empty());
    let variants: Vec<_> = (0..count)
        .flat_map(|index| {
            previous(index)
                .into_iter()
                .flat_map(|old| groups[old].iter())
                .map(move |&old| (index + 1, old))
        })
        .collect();
    let updates: Vec<_> = raw
        .entries()
        .filter_map(|(key, value)| {
            let RawConfigValue::List(values) = value else {
                return None;
            };
            if values.is_empty()
                || crate::profiles::is_filament_dev_key(key)
                || (key != "filament_ids" && !preset_owns_option(ProfileKind::Filament, key))
            {
                return None;
            }
            let values = if has_groups
                && values.len() == variant_count
                && crate::filament_options_with_variant().contains(&key.as_str())
            {
                variants
                    .iter()
                    .map(|&(_, old)| values[old].clone())
                    .collect()
            } else {
                (0..count)
                    .map(|index| {
                        previous(index)
                            .and_then(|old| values.get(old))
                            .unwrap_or(&values[0])
                            .clone()
                    })
                    .collect()
            };
            Some((key.clone(), values))
        })
        .collect();
    for (key, values) in updates {
        set_values(raw, &key, values);
    }
    // PresetBundle.cpp:5655-5840: the first three lists start with the process and end with the printer.
    for (key, first) in [
        ("different_settings_to_system", 1),
        ("inherits_group", 1),
        ("compatible_machine_expression_group", 1),
        ("compatible_process_expression_group", 0),
    ] {
        let Some(RawConfigValue::List(values)) = raw.get(key) else {
            continue;
        };
        let filaments = first..first + old_count;
        if let Some(entries) = values.get(filaments.clone()) {
            let entries: Vec<_> = (0..count)
                .filter_map(|index| Some(entries[previous(index)?].clone()))
                .collect();
            let mut values = values.clone();
            values.splice(filaments, entries);
            set_values(raw, key, values);
        }
    }
    if raw.contains_key("filament_self_index") {
        let ids = if has_groups {
            variants.iter().map(|&(slot, _)| text(slot)).collect()
        } else {
            (1..=count).map(text).collect()
        };
        set_values(raw, "filament_self_index", ids);
    }
}
