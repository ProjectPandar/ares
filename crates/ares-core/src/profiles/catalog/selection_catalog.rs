//! The catalog reduced to the selected presets and what their composition needs.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{Catalog, PresetCatalogHandle, ProfileDocument, ProfileKind, Record, Scope, invalid};
use crate::SliceError;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectionInput {
    machine: String,
    process: String,
    filaments: Vec<String>,
}

impl PresetCatalogHandle {
    /// A catalog with just the selected printer, process and filament slots,
    /// their parent/include chains and the documents their compatibility and
    /// Orca Filament Library exclusions need.
    pub fn selection_catalog_json(&self, selection_json: &str) -> Result<String, SliceError> {
        let selection: SelectionInput = serde_json::from_str(selection_json)
            .map_err(|error| invalid(format!("invalid selection JSON: {error}")))?;
        self.catalog().selection_catalog_json(&selection)
    }
}

impl Catalog {
    fn selection_catalog_json(&self, selection: &SelectionInput) -> Result<String, SliceError> {
        let mut selected = BTreeSet::new();
        let mut selected_filaments = Vec::new();
        for name in [&selection.machine] {
            self.select_for_catalog(
                ProfileKind::Machine,
                name,
                &mut selected,
                &mut selected_filaments,
            )?;
        }
        for name in [&selection.process] {
            self.select_for_catalog(
                ProfileKind::Process,
                name,
                &mut selected,
                &mut selected_filaments,
            )?;
        }
        for name in &selection.filaments {
            self.select_for_catalog(
                ProfileKind::Filament,
                name,
                &mut selected,
                &mut selected_filaments,
            )?;
        }
        for position in crate::profiles::compatible::selection_library_exclusion_positions(
            self,
            &selected_filaments,
        ) {
            self.collect_selection_position(position, &mut selected);
        }

        let mut vendor_positions: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut user_plain = Vec::new();
        let mut user_bundle = Vec::new();
        for &position in &selected {
            let record = &self.records[position];
            match record.scope {
                Scope::Default => {}
                Scope::Vendor(vendor) => vendor_positions.entry(vendor).or_default().push(position),
                Scope::User => {
                    let value = document_json(&record.document)?;
                    push_selection_import(
                        value,
                        record.document.from_bundle,
                        &mut user_plain,
                        &mut user_bundle,
                    );
                }
            }
        }
        let mut vendors = Vec::new();
        for (vendor, mut positions) in vendor_positions {
            positions.sort_unstable();
            vendors.push(self.selection_vendor_json(vendor, &positions)?);
        }
        let mut imports = Vec::new();
        if !user_plain.is_empty() {
            imports.push(json!({"profiles": user_plain}));
        }
        if !user_bundle.is_empty() {
            imports.push(json!({"profiles": user_bundle, "bundle": {}}));
        }
        serde_json::to_string(&json!({"vendors": vendors, "imports": imports}))
            .map_err(|error| invalid(format!("selection catalog cannot serialize: {error}")))
    }

    fn select_for_catalog(
        &self,
        kind: ProfileKind,
        name: &str,
        selected: &mut BTreeSet<usize>,
        selected_filaments: &mut Vec<usize>,
    ) -> Result<(), SliceError> {
        // A resolver miss keeps the project's imported values, so no catalog document is needed.
        let Some(position) = self.selectable_position(kind, name) else {
            return Ok(());
        };
        if kind == ProfileKind::Filament {
            selected_filaments.push(position);
        }
        self.collect_selection_position(position, selected);
        Ok(())
    }

    fn collect_selection_position(&self, position: usize, selected: &mut BTreeSet<usize>) {
        if !selected.insert(position) {
            return;
        }
        let record = &self.records[position];
        if let Some(parent) = record
            .document
            .inherits
            .as_deref()
            .filter(|name| !name.is_empty())
            && let Some(parent_position) = self.parent_position(record, parent)
        {
            self.collect_selection_position(parent_position, selected);
        }
        for name in &record.document.includes {
            if let Some(&include_position) =
                self.index.get(&(record.scope, record.kind, name.clone()))
            {
                self.collect_selection_position(include_position, selected);
            }
        }
    }

    fn selection_vendor_json(
        &self,
        vendor: usize,
        positions: &[usize],
    ) -> Result<Value, SliceError> {
        let mut files = Map::new();
        let mut lists: [Vec<Value>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        let mut models: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for &position in positions {
            self.push_selection_vendor_record(position, &mut files, &mut lists, &mut models)?;
        }
        let [process, filaments, machines] = lists;
        let mut machine_models = Vec::new();
        for (model, variants) in models {
            let sub_path = format!("selection_model_{model}.json");
            files.insert(
                sub_path.clone(),
                json!({
                    "type": "machine_model",
                    "name": model,
                    "model_id": model,
                    "nozzle_diameter": variants.into_iter().collect::<Vec<_>>().join(";"),
                }),
            );
            machine_models.push(json!({"sub_path": sub_path, "name": model}));
        }
        Ok(json!({
            "id": self.vendor_ids[vendor],
            "index": {
                "name": self.vendor_names[vendor],
                "version": self.vendor_versions[vendor],
                "machine_model_list": machine_models,
                "process_list": process,
                "filament_list": filaments,
                "machine_list": machines,
            },
            "files": files,
        }))
    }

    fn push_selection_vendor_record(
        &self,
        position: usize,
        files: &mut Map<String, Value>,
        lists: &mut [Vec<Value>; 3],
        models: &mut BTreeMap<String, BTreeSet<String>>,
    ) -> Result<(), SliceError> {
        let record = &self.records[position];
        let sub_path = format!("selection_{position}.json");
        files.insert(sub_path.clone(), document_json(&record.document)?);
        let entry = json!({"sub_path": sub_path, "name": record.document.name});
        let slot = match record.kind {
            ProfileKind::Process => 0,
            ProfileKind::Filament => 1,
            ProfileKind::Machine => 2,
        };
        lists[slot].push(entry);
        if slot != 2 {
            return Ok(());
        }
        if let Some((model, variant)) = self.selection_printer_model(position, record) {
            models.entry(model).or_default().insert(variant);
        }
        Ok(())
    }

    fn selection_printer_model(
        &self,
        position: usize,
        record: &Record,
    ) -> Option<(String, String)> {
        if record.document.instantiation.as_deref() == Some("false") {
            return None;
        }
        let (model, variant) = self.printer_identity(position).ok()?;
        (!model.is_empty() && !variant.is_empty()).then_some((model, variant))
    }
}

fn push_selection_import(
    value: Value,
    from_bundle: bool,
    plain: &mut Vec<Value>,
    bundle: &mut Vec<Value>,
) {
    if from_bundle {
        bundle.push(value);
    } else {
        plain.push(value);
    }
}

fn document_json(document: &ProfileDocument) -> Result<Value, SliceError> {
    let mut object = Map::new();
    for (key, value) in &document.fields {
        object.insert(
            key.clone(),
            serde_json::to_value(value)
                .map_err(|error| invalid(format!("profile document cannot serialize: {error}")))?,
        );
    }
    object.insert("type".to_owned(), Value::String(document.kind.clone()));
    object.insert("name".to_owned(), Value::String(document.name.clone()));
    if let Some(inherits) = &document.inherits {
        object.insert("inherits".to_owned(), Value::String(inherits.clone()));
    }
    if let Some(instantiation) = &document.instantiation {
        object.insert(
            "instantiation".to_owned(),
            Value::String(instantiation.clone()),
        );
    }
    if !document.includes.is_empty() {
        object.insert(
            "include".to_owned(),
            if document.includes.len() == 1 {
                Value::String(document.includes[0].clone())
            } else {
                json!(document.includes)
            },
        );
    }
    Ok(Value::Object(object))
}
