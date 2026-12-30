use std::collections::{BTreeMap, BTreeSet};

use crate::PublishedConfig;
use crate::PublishedMaterialEntry;
use crate::SliceError;
use crate::profiles::PresetCatalogHandle;
use crate::profiles::PresetSelection;
use crate::profiles::project_selection::PresetRecord;

use super::super::catalog::Candidate;
use super::super::{ConfigMap, booleans, set_booleans, set_strings, strings};

pub(crate) struct MaterialState<'a> {
    pub catalog: Vec<Candidate>,
    pub catalog_source: &'a PresetCatalogHandle,
    pub payload: ConfigMap,
    pub entries: Vec<PublishedMaterialEntry>,
    pub slots: Vec<String>,
    pub project: ConfigMap,
    pub configs: BTreeMap<String, ConfigMap>,
    pub edited_name: String,
    pub edited_config: ConfigMap,
    pub edited_survives_load: bool,
    pub records: Vec<PresetRecord>,
    pub full_dedup: BTreeMap<String, (String, ConfigMap)>,
    pub skipped: Vec<String>,
    pub replacements: Vec<String>,
    pub relocations: BTreeMap<usize, usize>,
    pub mixed_final: BTreeSet<usize>,
    pub exact_names: BTreeMap<i32, String>,
    pub virtual_gaps: BTreeSet<usize>,
    pub physical_capacity: usize,
    pub material_applied: bool,
}

pub(crate) struct MaterialStateInit<'a> {
    pub selection: &'a PresetSelection,
    pub catalog_source: &'a PresetCatalogHandle,
    pub receiver_printer: &'a ConfigMap,
    pub published: &'a PublishedConfig,
    pub slots: Vec<String>,
    pub filaments: &'a [ConfigMap],
    pub project: ConfigMap,
    pub catalog: Vec<Candidate>,
    pub skipped: Vec<String>,
    pub replacements: Vec<String>,
    pub relocations: BTreeMap<usize, usize>,
}

impl<'a> MaterialState<'a> {
    pub(crate) fn new(input: MaterialStateInit<'a>) -> Self {
        let MaterialStateInit {
            selection,
            catalog_source,
            receiver_printer,
            published,
            slots,
            filaments,
            project,
            catalog,
            skipped,
            replacements,
            relocations,
        } = input;
        let records = selection.filament.records.as_ref().clone();
        let mut configs = BTreeMap::new();
        for record in &records {
            configs
                .entry(record.name.clone())
                .or_insert_with(|| record.config.0.as_map().clone());
        }
        for (slot, config) in slots.iter().zip(filaments) {
            configs
                .entry(slot.clone())
                .or_insert_with(|| config.clone());
        }
        let edited_name = selection.filament.edited.name.clone();
        let edited_config = selection.filament.edited.config.0.as_map().clone();
        let payload = published.config.as_map().clone();
        let entries = published.material_keys.clone();
        let nozzles = super::super::raw_tokens(receiver_printer.get("nozzle_diameter"))
            .len()
            .max(1);
        let technology = super::super::first_string(receiver_printer, "printer_technology");
        let semm = super::super::first_string(receiver_printer, "single_extruder_multi_material");
        let semm = !matches!(semm.as_str(), "0" | "false" | "False");
        let physical_capacity = if technology == "SLA" || semm {
            super::super::overlay_place::MAX_SLOTS
        } else {
            nozzles
        };
        Self {
            catalog,
            catalog_source,
            payload,
            entries,
            slots,
            project,
            configs,
            edited_name,
            edited_config,
            edited_survives_load: false,
            records,
            full_dedup: BTreeMap::new(),
            skipped,
            replacements,
            relocations,
            mixed_final: BTreeSet::new(),
            exact_names: BTreeMap::new(),
            virtual_gaps: BTreeSet::new(),
            physical_capacity,
            material_applied: false,
        }
    }

    pub(crate) fn is_mixed(&self, slot: usize) -> bool {
        booleans(&self.project, "filament_is_mixed")
            .get(slot)
            .copied()
            .unwrap_or(false)
    }

    pub(crate) fn stored_config(&self, name: &str) -> ConfigMap {
        self.configs.get(name).cloned().unwrap_or_default()
    }

    pub(crate) fn write_config(&mut self, slot: usize) -> &mut ConfigMap {
        let name = self.slots[slot].clone();
        if self.edited_survives_load && name == self.edited_name {
            &mut self.edited_config
        } else {
            self.configs.entry(name).or_default()
        }
    }

    pub(crate) fn effective_config(&self, slot: usize) -> ConfigMap {
        let name = &self.slots[slot];
        if self.edited_survives_load && *name == self.edited_name {
            self.edited_config.clone()
        } else {
            self.stored_config(name)
        }
    }

    pub(crate) fn finalize_placeholder(&mut self, slot: usize) {
        let mut flags = booleans(&self.project, "filament_is_mixed");
        if slot < flags.len() {
            flags[slot] = true;
            set_booleans(&mut self.project, "filament_is_mixed", flags);
        }
        self.mixed_final.insert(slot);
        self.material_applied = true;
    }

    pub(crate) fn ensure_config(&mut self, name: &str) -> Result<(), SliceError> {
        if self.configs.contains_key(name) {
            return Ok(());
        }
        let Some(candidate) = self.catalog.iter().find(|candidate| candidate.name == name) else {
            self.configs.entry(name.to_owned()).or_default();
            return Ok(());
        };
        let Some(position) = candidate.position else {
            self.configs.entry(name.to_owned()).or_default();
            return Ok(());
        };
        let (config, _) = crate::profiles::project_selection::load_config(
            self.catalog_source.catalog(),
            crate::ProfileKind::Filament,
            position,
        )?;
        self.configs
            .insert(name.to_owned(), config.0.as_map().clone());
        Ok(())
    }

    pub(crate) fn set_project_colour(&mut self, slot: usize, colour: &str) {
        let mut colours = strings(&self.project, "filament_colour");
        if slot < colours.len() {
            colours[slot] = colour.to_owned();
            set_strings(&mut self.project, "filament_colour", colours);
        }
        let mut multi = strings(&self.project, "filament_multi_colour");
        if slot < multi.len() {
            multi[slot] = colour.to_owned();
            set_strings(&mut self.project, "filament_multi_colour", multi);
        }
    }

    pub(crate) fn add_detached(&mut self, name: String, config: ConfigMap, filament_id: String) {
        let filament_type = super::super::first_string(&config, "filament_type");
        let filament_vendor = super::super::first_string(&config, "filament_vendor");
        self.configs.insert(name.clone(), config);
        let candidate = Candidate {
            name: name.clone(),
            alias: String::new(),
            setting_id: String::new(),
            renamed_from: Vec::new(),
            visible: true,
            compatible: true,
            filament_id,
            filament_type,
            filament_vendor,
            position: None,
        };
        let key = crate::profiles::catalog::sort_key(&name);
        let index = self
            .catalog
            .partition_point(|existing| crate::profiles::catalog::sort_key(&existing.name) <= key);
        self.catalog.insert(index, candidate);
    }

    pub(crate) fn finish(&self) -> (Vec<String>, Vec<ConfigMap>) {
        let filaments = self
            .slots
            .iter()
            .map(|name| {
                if self.edited_survives_load && *name == self.edited_name {
                    self.edited_config.clone()
                } else {
                    self.configs.get(name).cloned().unwrap_or_default()
                }
            })
            .collect::<Vec<_>>();
        (self.slots.clone(), filaments)
    }
}
