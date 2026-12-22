use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::SliceError;

use super::super::{
    PackagePath, ProjectArchive,
    model_xml::{ModelDocument, ModelObject},
    relationships::{MODEL_RELATIONSHIP_TYPE, Relationships},
    xml::{XmlRole, deserialize_root_model, deserialize_xml},
};

pub(super) struct ModelGraph {
    pub models: Vec<LoadedModel>,
    pub root_backup_ids: BTreeMap<u32, i32>,
    identities: BTreeMap<(PackagePath, u32), (usize, usize)>,
    import_paths: BTreeMap<String, PackagePath>,
}

pub(super) struct LoadedModel {
    pub path: PackagePath,
    pub document: ModelDocument,
    authorized_targets: BTreeSet<PackagePath>,
}

impl ModelGraph {
    pub fn root(&self) -> &LoadedModel {
        &self.models[0]
    }

    /// The loaded `ModelInfo::metadata_items`: `_handle_end_metadata` stores every item once more
    /// unescaped (bbs_3mf.cpp:4255-4258), sub-models before the root (1881-1950), and the root
    /// relationships' last cover thumbnails (5160-5165) fill the absent `Thumbnail_*` items
    /// (1967-1970).
    pub fn model_info(&self, root_relationships: &Relationships) -> BTreeMap<String, String> {
        let mut items: BTreeMap<_, _> = self.models[1..]
            .iter()
            .chain([self.root()])
            .flat_map(|model| &model.document.metadata)
            .filter(|item| !item.name.is_empty())
            .map(|item| (item.name.clone(), xml_unescape(&item.value)))
            .collect();
        for (name, kind) in [
            ("Thumbnail_Small", "cover-thumbnail-small"),
            ("Thumbnail_Middle", "cover-thumbnail-middle"),
        ] {
            if let Some(cover) = root_relationships
                .relationships
                .iter()
                .rfind(|relationship| {
                    relationship
                        .relationship_type
                        .starts_with("http://schemas.bambulab.com/")
                        && relationship.relationship_type.ends_with(kind)
                })
                && !cover.target.is_empty()
            {
                items
                    .entry(name.to_owned())
                    .or_insert_with(|| cover.target.clone());
            }
        }
        items
    }

    pub fn object(
        &self,
        path: &PackagePath,
        object_id: u32,
    ) -> Result<(&LoadedModel, &ModelObject), SliceError> {
        let &(model_index, object_index) = self
            .identities
            .get(&(path.clone(), object_id))
            .ok_or_else(|| {
                SliceError::InvalidInput(format!(
                    "project component references missing object ({:?}, {object_id})",
                    path.as_str()
                ))
            })?;
        Ok((
            &self.models[model_index],
            &self.models[model_index].document.resources.objects[object_index],
        ))
    }

    /// bbs_3mf.cpp:3661-3663/4867-4891: exact literal importer ID lookup.
    pub fn imported_object(
        &self,
        namespace: &str,
        object_id: u32,
    ) -> Option<(&LoadedModel, &ModelObject)> {
        let path = self.import_paths.get(namespace)?;
        let &(model, object) = self.identities.get(&(path.clone(), object_id))?;
        Some((
            &self.models[model],
            &self.models[model].document.resources.objects[object],
        ))
    }

    pub fn import_namespace(&self, path: &PackagePath) -> &str {
        if *path == self.root().path {
            ""
        } else {
            self.import_paths
                .iter()
                .find(|(_, target)| *target == path)
                .map(|(namespace, _)| namespace.as_str())
                .unwrap()
        }
    }

    pub fn component_target(
        &self,
        owner: &LoadedModel,
        path: Option<&str>,
    ) -> Result<PackagePath, SliceError> {
        let Some(path) = path else {
            return Ok(owner.path.clone());
        };
        let target = owner.path.resolve(path)?;
        if target != owner.path && !owner.authorized_targets.contains(&target) {
            return Err(SliceError::InvalidInput(format!(
                "component path {:?} is not authorized by relationships owned by {:?}",
                target.as_str(),
                owner.path.as_str()
            )));
        }
        Ok(target)
    }
}

pub(super) fn load(
    archive: &mut ProjectArchive<'_>,
    archive_paths: &BTreeSet<PackagePath>,
    root: PackagePath,
    mut prefetched_root: Option<(PackagePath, Vec<u8>)>,
) -> Result<ModelGraph, SliceError> {
    let mut import_paths = BTreeMap::from([(String::new(), root.clone())]);
    let mut queue = VecDeque::from([root.clone()]);
    let mut loaded_paths = BTreeSet::new();
    let mut models = Vec::new();
    let mut root_backup_ids = BTreeMap::new();

    while let Some(path) = queue.pop_front() {
        if !loaded_paths.insert(path.clone()) {
            continue;
        }
        let bytes = match prefetched_root
            .as_mut()
            .filter(|(cached, _)| *cached == path)
        {
            Some((_, cached)) => std::mem::take(cached),
            None => archive.read(&path)?,
        };
        let mut document = if path == root {
            deserialize_root_model(&bytes, &mut root_backup_ids)?
        } else {
            deserialize_xml::<ModelDocument<Option<serde::de::IgnoredAny>>>(&bytes, XmlRole::Model)?
                .into_resource_document()
        };
        document.inherit_metadata_names();
        document.validate()?;

        let relationship_part = relationship_part(&path)?;
        let relationships = if archive_paths.contains(&relationship_part) {
            let bytes = archive.read(&relationship_part)?;
            deserialize_xml::<Relationships>(&bytes, XmlRole::Relationships)?
        } else {
            Relationships {
                relationships: Vec::new(),
            }
        };
        relationships.validate_unique_ids(&path)?;
        let mut authorized_targets = BTreeSet::new();
        for relationship in relationships
            .relationships
            .iter()
            .filter(|entry| entry.relationship_type == MODEL_RELATIONSHIP_TYPE)
        {
            let target = path.resolve(&relationship.target)?;
            import_paths.insert(relationship.target.clone(), target.clone());
            authorized_targets.insert(target.clone());
            queue.push_back(target);
        }

        enqueue_component_targets(&path, &document, &authorized_targets, &mut queue)?;
        models.push(LoadedModel {
            path,
            document,
            authorized_targets,
        });
    }

    validate_archive_ownership(archive_paths)?;
    let mut identities = BTreeMap::new();
    for (model_index, model) in models.iter().enumerate() {
        for (object_index, object) in model.document.resources.objects.iter().enumerate() {
            if identities
                .insert((model.path.clone(), object.id), (model_index, object_index))
                .is_some()
            {
                return Err(SliceError::InvalidInput(format!(
                    "project repeats object identity ({:?}, {})",
                    model.path.as_str(),
                    object.id
                )));
            }
        }
    }
    let graph = ModelGraph {
        models,
        root_backup_ids,
        identities,
        import_paths,
    };
    validate_component_identities(&graph)?;
    Ok(graph)
}

fn validate_component_identities(graph: &ModelGraph) -> Result<(), SliceError> {
    for model in &graph.models {
        for object in &model.document.resources.objects {
            let Some(components) = &object.components else {
                continue;
            };
            for component in &components.components {
                let target = graph.component_target(model, component.path.as_deref())?;
                graph.object(&target, component.object_id)?;
            }
        }
    }
    Ok(())
}

fn enqueue_component_targets(
    owner: &PackagePath,
    document: &ModelDocument,
    authorized_targets: &BTreeSet<PackagePath>,
    queue: &mut VecDeque<PackagePath>,
) -> Result<(), SliceError> {
    for object in &document.resources.objects {
        let Some(components) = &object.components else {
            continue;
        };
        for component in &components.components {
            let target = match component.path.as_deref() {
                Some(component_path) => owner.resolve(component_path)?,
                None => owner.clone(),
            };
            if target != *owner && !authorized_targets.contains(&target) {
                return Err(SliceError::InvalidInput(format!(
                    "component path {:?} is not authorized by relationships owned by {:?}",
                    target.as_str(),
                    owner.as_str()
                )));
            }
            if target != *owner {
                queue.push_back(target);
            }
        }
    }
    Ok(())
}

fn relationship_part(owner: &PackagePath) -> Result<PackagePath, SliceError> {
    let value = match owner.as_str().rsplit_once('/') {
        Some((directory, file)) => format!("{directory}/_rels/{file}.rels"),
        None => format!("_rels/{}.rels", owner.as_str()),
    };
    PackagePath::entry(value.as_bytes())
}

fn validate_archive_ownership(archive_paths: &BTreeSet<PackagePath>) -> Result<(), SliceError> {
    for path in archive_paths {
        if !path.as_str().ends_with(".model.rels") {
            continue;
        }
        let owner = relationship_owner(path)?;
        if !archive_paths.contains(&owner) {
            return Err(SliceError::InvalidInput(format!(
                "project relationship part {:?} has no owning model",
                path.as_str()
            )));
        }
    }
    Ok(())
}

fn relationship_owner(path: &PackagePath) -> Result<PackagePath, SliceError> {
    let (directory, file) = if let Some(file) = path.as_str().strip_prefix("_rels/") {
        (None, file)
    } else if let Some((directory, file)) = path.as_str().rsplit_once("/_rels/") {
        (Some(directory), file)
    } else {
        return Err(SliceError::InvalidInput(format!(
            "project relationship part {:?} has no owning model",
            path.as_str()
        )));
    };
    let Some(owner_file) = file
        .strip_suffix(".rels")
        .filter(|file| !file.contains('/'))
    else {
        return Err(SliceError::InvalidInput(format!(
            "project relationship part {:?} has no owning model",
            path.as_str()
        )));
    };
    PackagePath::entry(
        directory
            .map_or_else(
                || owner_file.to_owned(),
                |directory| format!("{directory}/{owner_file}"),
            )
            .as_bytes(),
    )
}

/// `xml_unescape` (utils.cpp:1686-1720): only `&lt;`, `&gt;` and `&amp;`.
fn xml_unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let (replacement, length) = [("&lt;", '<'), ("&gt;", '>'), ("&amp;", '&')]
            .into_iter()
            .find(|(entity, _)| rest.starts_with(entity))
            .map_or(('&', 1), |(entity, character)| (character, entity.len()));
        out.push(replacement);
        rest = &rest[length..];
    }
    out.push_str(rest);
    out
}
