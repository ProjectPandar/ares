use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::SliceError;

use super::super::{
    PackagePath, ProjectArchive, ProjectObject,
    model_xml::{ModelDocument, ModelObject, StreamedMesh, StreamedModel, stream_model_document},
    relationships::{Relationships, is_model_relationship_type},
    xml::{XmlRole, deserialize_normalized, expat::stream::StreamError, invalid_xml},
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
    pub meshes: Vec<Option<StreamedMesh>>,
    authorized_targets: BTreeSet<PackagePath>,
}

impl LoadedModel {
    pub fn mesh(&self, object_id: u32) -> Option<&StreamedMesh> {
        let index = self
            .document
            .resources
            .objects
            .iter()
            .position(|object| object.id == object_id)?;
        self.meshes.get(index)?.as_ref()
    }
}

impl ModelGraph {
    pub fn root(&self) -> &LoadedModel {
        &self.models[0]
    }

    /// Malformed paint warnings in volume order: the original calls
    /// `set_triangle_from_string` once per ModelVolume using the mesh.
    pub fn load_warnings(&self, objects: &[ProjectObject]) -> Vec<String> {
        let drops = self.paint_drops();
        if drops.is_empty() {
            return Vec::new();
        }
        let mut warnings = Vec::new();
        for volume in objects.iter().flat_map(|object| object.volumes()) {
            let key = (volume.source_model_path().to_owned(), volume.id());
            let Some(triangles) = drops.get(&key) else {
                continue;
            };
            warnings.extend(triangles.iter().map(|&triangle| {
                format!(
                    "set_triangle_from_string: dropping malformed paint data of triangle {triangle}"
                )
            }));
        }
        warnings
    }

    fn paint_drops(&self) -> BTreeMap<(String, u32), &[usize]> {
        let mut drops = BTreeMap::new();
        for model in &self.models {
            collect_paint_drops(model, &mut drops);
        }
        drops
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
                SliceError::model_read(SliceError::InvalidInput(format!(
                    "project component references missing object ({:?}, {object_id})",
                    path.as_str()
                )))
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
        PackagePath::entry(path.as_bytes())
    }

    pub fn component_target_authorized(
        &self,
        owner: &LoadedModel,
        path: Option<&str>,
    ) -> Result<PackagePath, SliceError> {
        let target = self.component_target(owner, path)?;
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
    root: PackagePath,
    package_relationships: &Relationships,
) -> Result<ModelGraph, SliceError> {
    let mut import_paths = BTreeMap::from([(String::new(), root.clone())]);
    let mut queue = VecDeque::from([root.clone()]);
    let root_relationship_part = relationship_part(&root)?;
    let has_root_relationships = archive.locate(&root_relationship_part).is_some();
    for relationship in package_relationships
        .relationships
        .iter()
        .filter(|entry| is_model_relationship_type(&entry.relationship_type))
    {
        let target = PackagePath::entry(relationship.target.as_bytes())?;
        import_paths.insert(relationship.target.clone(), target.clone());
        if has_root_relationships && target != root {
            queue.push_back(target);
        }
    }
    let mut loaded_paths = BTreeSet::new();
    let mut models = Vec::new();
    let mut root_backup_ids = BTreeMap::new();

    while let Some(path) = queue.pop_front() {
        if !loaded_paths.insert(path.clone()) {
            continue;
        }
        let map_stream = |error: StreamError| match error {
            StreamError::Xml(reason) | StreamError::Sink(reason) => {
                invalid_xml(XmlRole::Model, reason)
            }
        };
        let (xml, meshes): StreamedModel = archive.stream_entry(&path, |reader, size| {
            let backup_ids = (path == root).then_some(&mut root_backup_ids);
            stream_model_document(reader, XmlRole::Model, backup_ids, size).map_err(map_stream)
        })?;
        let mut document = if path == root {
            deserialize_normalized::<ModelDocument>(&xml, XmlRole::Model)?
        } else {
            deserialize_normalized::<ModelDocument<Option<serde::de::IgnoredAny>>>(
                &xml,
                XmlRole::Model,
            )?
            .into_resource_document()
        };
        document.inherit_metadata_names();
        for mesh in meshes.iter().flatten() {
            mesh.validate_vertices(document.unit.millimeter_factor())?;
        }

        let mut authorized_targets = BTreeSet::new();
        if path == root {
            let relationship_part = relationship_part(&path)?;
            let relationships = load_relationships(archive, &relationship_part);
            for relationship in relationships
                .relationships
                .iter()
                .filter(|entry| is_model_relationship_type(&entry.relationship_type))
            {
                let target = PackagePath::entry(relationship.target.as_bytes())?;
                import_paths.insert(relationship.target.clone(), target.clone());
                authorized_targets.insert(target.clone());
                queue.push_back(target);
            }
        }

        models.push(LoadedModel {
            path,
            document,
            meshes,
            authorized_targets,
        });
    }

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
    Ok(ModelGraph {
        models,
        root_backup_ids,
        identities,
        import_paths,
    })
}

fn collect_paint_drops<'a>(
    model: &'a LoadedModel,
    drops: &mut BTreeMap<(String, u32), &'a [usize]>,
) {
    for (index, object) in model.document.resources.objects.iter().enumerate() {
        let mesh = model.meshes.get(index).and_then(Option::as_ref);
        if let Some(mesh) = mesh
            && !mesh.paint_warnings.is_empty()
        {
            drops.insert(
                (model.path.as_str().to_owned(), object.id),
                mesh.paint_warnings.as_slice(),
            );
        }
    }
}

fn load_relationships(
    archive: &mut ProjectArchive<'_>,
    relationship_part: &PackagePath,
) -> Relationships {
    let Ok(bytes) = archive.read(relationship_part) else {
        return Relationships {
            relationships: Vec::new(),
        };
    };
    crate::project::relationships::parse_tolerant(&bytes)
}

fn relationship_part(owner: &PackagePath) -> Result<PackagePath, SliceError> {
    let value = match owner.as_str().rsplit_once('/') {
        Some((directory, file)) => format!("{directory}/_rels/{file}.rels"),
        None => format!("_rels/{}.rels", owner.as_str()),
    };
    PackagePath::entry(value.as_bytes())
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
