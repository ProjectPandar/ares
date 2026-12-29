use std::collections::BTreeMap;

impl crate::CliSavedSlicedProject<'_> {
    /// Saved printer model and system name for the downward default target list.
    pub fn saved_printer_identity(&self) -> Option<crate::SavedPrinterIdentity> {
        let raw = self.loaded.embedded_raw()?;
        crate::SavedPrinterIdentity::from_raw_settings(raw).ok()
    }

    /// Evaluates downward targets against the imported plates (`OrcaSlicer.cpp:4823-4894`).
    pub fn check_downward(
        &self,
        selection: i32,
        machines: &[crate::DownwardMachine],
    ) -> Vec<String> {
        let selected = u32::try_from(selection).ok().filter(|&id| id != 0);
        let mut report = Vec::new();
        crate::downward::check_project(
            self.loaded.project(),
            selected,
            (!machines.is_empty()).then_some((machines, &mut report)),
        );
        report
    }
}

fn source_index_for_copy(
    object: &crate::ProjectObject,
    sources: &[crate::ProjectObject],
) -> Option<usize> {
    sources.iter().position(|source| {
        object
            .name()
            .strip_prefix(source.name())
            .and_then(|rest| rest.strip_prefix('_'))
            .is_some_and(|copy| !copy.is_empty() && copy.bytes().all(|byte| byte.is_ascii_digit()))
            && source.source_model_path() == object.source_model_path()
            && source.object_overrides() == object.object_overrides()
            && source.region_overrides() == object.region_overrides()
            && source.volumes().len() == object.volumes().len()
            && source
                .volumes()
                .iter()
                .zip(object.volumes())
                .all(|(left, right)| {
                    left.mesh().geometry_identity() == right.mesh().geometry_identity()
                        && left.volume_type() == right.volume_type()
                        && left.transform() == right.transform()
                })
    })
}

fn exported_object(
    object: &crate::ProjectObject,
    source_objects: &[crate::ProjectObject],
    original_objects: &[super::super::geometry::Object],
    original_ids: &BTreeMap<u32, usize>,
    (reset_restored, bbl_family): (bool, bool),
) -> Option<(u32, super::super::geometry::Object)> {
    let source = original_ids
        .get(&object.id())
        .copied()
        .or_else(|| source_index_for_copy(object, source_objects))?;
    let mut saved = original_objects[source].clone();
    saved.name = object.name().to_owned();
    saved.backup_id = if reset_restored {
        saved.backup_id_floor = 0;
        None
    } else {
        object.backup_id.filter(|_| bbl_family)
    };
    saved.instances = object
        .instances()
        .iter()
        .zip(&saved.instances)
        .map(|(instance, _)| crate::project::export::geometry::Instance {
            transform: instance.transform(),
            printable: instance.printable(),
            assemble: instance.assemble(),
        })
        .collect();
    Some((object.id(), saved))
}

pub(super) fn organized_objects(
    project: &crate::Project,
    source_objects: &[crate::ProjectObject],
    original_objects: &[super::super::geometry::Object],
    flags: (bool, bool),
) -> (
    Vec<super::super::geometry::Object>,
    std::collections::BTreeSet<u32>,
) {
    let original_ids: BTreeMap<u32, usize> = source_objects
        .iter()
        .enumerate()
        .map(|(index, object)| (object.id(), index))
        .collect();
    let mut organized = Vec::with_capacity(project.objects().len());
    let mut keep = std::collections::BTreeSet::new();
    for object in project.objects() {
        let Some((id, saved)) = exported_object(
            object,
            source_objects,
            original_objects,
            &original_ids,
            flags,
        ) else {
            continue;
        };
        keep.insert(id);
        organized.push(saved);
    }
    (organized, keep)
}
