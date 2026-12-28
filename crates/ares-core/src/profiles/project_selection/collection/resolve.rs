//! One-pass preset resolution for a collection (`PresetBundle.cpp:7789-7840`):
//! collection defaults are built once and each preset file is converted once;
//! a child is a copy of its resolved parent plus its own converted keys.

use std::collections::BTreeMap;

use crate::{
    ProfileKind, SliceError,
    profiles::{
        catalog::Catalog,
        preset_normalization::{extend_default_config_length, normalize},
        project_selection::PresetConfig,
    },
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

struct ConvertedLayer {
    fields: BTreeMap<String, RawConfigValue>,
    filament_id: Option<String>,
}

struct Resolver<'a> {
    catalog: &'a Catalog,
    kind: ProfileKind,
    defaults: PresetConfig,
    layers: Vec<Option<ConvertedLayer>>,
    resolved: Vec<Option<(PresetConfig, String)>>,
    visiting: Vec<bool>,
    reused: Vec<bool>,
}

impl<'a> Resolver<'a> {
    fn new(catalog: &'a Catalog, kind: ProfileKind, defaults: PresetConfig) -> Self {
        let len = catalog.record_count();
        let mut reused = vec![false; len];
        for position in 0..len {
            let Some(parent) = catalog
                .record_inherits(position)
                .filter(|name| !name.is_empty())
            else {
                continue;
            };
            if let Some(parent) = catalog.parent_position(catalog.record(position), parent) {
                reused[parent] = true;
            }
        }
        Self {
            catalog,
            kind,
            defaults,
            layers: (0..len).map(|_| None).collect(),
            resolved: (0..len).map(|_| None).collect(),
            visiting: vec![false; len],
            reused,
        }
    }

    fn parent_of(&self, position: usize) -> Result<Option<usize>, SliceError> {
        let Some(parent) = self
            .catalog
            .record_inherits(position)
            .filter(|name| !name.is_empty())
        else {
            return Ok(None);
        };
        self.catalog
            .parent_position(self.catalog.record(position), parent)
            .map(Some)
            .ok_or_else(|| {
                SliceError::InvalidInput(format!(
                    "parent profile '{parent}' was not found for '{}'",
                    self.catalog.record_name(position)
                ))
            })
    }

    fn ensure_layer(&mut self, position: usize) -> Result<(), SliceError> {
        if self.layers[position].is_some() {
            return Ok(());
        }
        let document = self.catalog.resolved_own_document(position)?;
        let filament_id = document
            .fields
            .get("filament_id")
            .map(|value| value.token().unwrap_or_default());
        let mut raw = ProjectSettingsRaw::default();
        raw.extend(document.fields.clone());
        raw.handle_legacy();
        if self.kind == ProfileKind::Machine {
            raw.normalize_loaded_composites();
        }
        let fields: BTreeMap<String, RawConfigValue> = raw
            .into_entries()
            .into_iter()
            .filter(|(key, _)| self.defaults.0.contains_key(key))
            .collect();
        let mut normalized = ProjectSettingsRaw::from_entries(fields);
        normalized
            .normalize_wire_vector_shapes()
            .map_err(SliceError::InvalidInput)?;
        self.layers[position] = Some(ConvertedLayer {
            fields: normalized.into_entries(),
            filament_id,
        });
        Ok(())
    }

    fn resolve(&mut self, position: usize) -> Result<(), SliceError> {
        if self.resolved[position].is_some() {
            return Ok(());
        }
        if self.visiting[position] {
            return Err(SliceError::InvalidInput(
                "profile inheritance cycle".to_owned(),
            ));
        }
        self.visiting[position] = true;
        self.ensure_layer(position)?;
        let parent = self.parent_of(position)?;
        let (mut config, mut filament_id) = match parent {
            Some(parent) => {
                self.resolve(parent)?;
                let (config, filament_id) = self.resolved[parent].as_ref().unwrap();
                (config.clone(), filament_id.clone())
            }
            None => (self.defaults.clone(), String::new()),
        };
        if self.reused[position] {
            let layer = self.layers[position].as_ref().unwrap();
            apply_layer(&mut config, layer);
            if let Some(id) = &layer.filament_id {
                filament_id.clone_from(id);
            }
        } else {
            let layer = self.layers[position].take().unwrap();
            apply_owned_layer(&mut config, layer.fields);
            if let Some(id) = layer.filament_id {
                filament_id = id;
            }
        }
        config.set_string(
            "inherits",
            if self.catalog.is_user_scope(position) {
                self.catalog.leaf_inherits(position).unwrap_or_default()
            } else {
                String::new()
            },
        );
        extend_default_config_length(&mut config.0)?;
        normalize(&mut config.0, self.kind)?;
        self.resolved[position] = Some((config, filament_id));
        self.visiting[position] = false;
        Ok(())
    }
}

fn apply_owned_layer(config: &mut PresetConfig, fields: BTreeMap<String, RawConfigValue>) {
    for (key, value) in fields {
        if config.0.contains_key(&key) {
            config.0.insert(key, value);
        }
    }
}

fn apply_layer(config: &mut PresetConfig, layer: &ConvertedLayer) {
    for (key, value) in &layer.fields {
        if config.0.contains_key(key) {
            config.0.insert(key.clone(), value.clone());
        }
    }
}

pub(super) fn resolve_kind(
    catalog: &Catalog,
    kind: ProfileKind,
    defaults: PresetConfig,
) -> Result<Vec<Option<(PresetConfig, String)>>, SliceError> {
    let mut resolver = Resolver::new(catalog, kind, defaults);
    for position in catalog.selectable_positions(kind) {
        if catalog.missing_parent(position).is_some() {
            continue;
        }
        resolver.resolve(position)?;
    }
    Ok(resolver.resolved)
}

impl super::Collection {
    pub(in crate::profiles::project_selection) fn add_imported(
        &mut self,
        catalog: &Catalog,
        position: usize,
    ) -> Result<(), SliceError> {
        if catalog.missing_parent(position).is_some() || !catalog.is_selectable_record(position) {
            return Ok(());
        }
        let document = catalog.document(position);
        let kind = ProfileKind::parse(&document.kind)?;
        if kind != self.kind {
            return Ok(());
        }
        let (config, filament_id) = load_config(catalog, kind, position)?;
        let version = document
            .fields
            .get("version")
            .and_then(RawConfigValue::token)
            .unwrap_or_else(|| "0.0.0.0".to_owned());
        let record = crate::profiles::project_selection::PresetRecord {
            name: document.name.clone(),
            version: super::version(&version)?,
            default: false,
            system: false,
            external: false,
            project_local: false,
            visible: true,
            dirty: false,
            filament_id,
            config,
        };
        let insert_at = self.records[1..]
            .iter()
            .position(|existing| record.name < existing.name)
            .map_or(self.records.len(), |offset| offset + 1);
        self.records.insert(insert_at, record);
        for (_, index) in &mut self.renamed {
            if *index >= insert_at {
                *index += 1;
            }
        }
        self.records[0].visible = !self.records[1..].iter().any(|record| record.visible);
        Ok(())
    }
}

pub(crate) fn load_config(
    catalog: &Catalog,
    kind: ProfileKind,
    position: usize,
) -> Result<(PresetConfig, String), SliceError> {
    let defaults = PresetConfig::defaults(kind)?;
    let mut resolver = Resolver::new(catalog, kind, defaults);
    resolver.resolve(position)?;
    resolver.resolved[position]
        .take()
        .ok_or_else(|| SliceError::InvalidInput("preset config was not resolved".to_owned()))
}
