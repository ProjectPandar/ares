use super::geometry::SavedModel;
use crate::{Project, SliceError, SlicerContext};

/// The saved project with the copies that `PartPlate::duplicate_all_instance`
/// (`PartPlate.cpp:4785-4849`) appends to the selected plate for `--repetitions`.
pub(super) struct Repetitions {
    pub(super) project: Project,
    originals: usize,
    sources: Vec<usize>,
}

impl Repetitions {
    pub(super) fn new(project: &Project, plate: u32, context: &SlicerContext<'_>) -> Option<Self> {
        let copies = u32::try_from(context.cli_repetitions - 1).ok()?;
        if copies == 0 {
            return None;
        }
        let index = project
            .plates()
            .iter()
            .position(|saved| saved.id() == plate)?;
        let originals = project.objects().len();
        let mut project = project.copy_for_slice();
        let sources = project.duplicate_plate_instances(index, copies, context.cli_skip_objects);
        Some(Self {
            project,
            originals,
            sources,
        })
    }

    /// The `ObjectBase` ids of the copies (`Model.cpp:1267-1354`).
    pub(super) fn object_ids(&self) -> u32 {
        self.project.objects()[self.originals..]
            .iter()
            .map(|copy| 4 + 14 * copy.volumes().len() as u32 + copy.instances().len() as u32)
            .sum()
    }

    /// Append the copies to the exported model of the original objects.
    pub(super) fn append_to(&self, model: &mut SavedModel) {
        let copies = &self.project.objects()[self.originals..];
        for (copy, &source) in copies.iter().zip(&self.sources) {
            let mut object = model.objects[source].clone();
            copy.name().clone_into(&mut object.name);
            object.backup_id = None;
            model.objects.push(object);
        }
        // Skipped originals are no longer printable (`PartPlate.cpp:4802-4810`).
        for (object, placed) in model.objects.iter_mut().zip(self.project.objects()) {
            for (instance, placed) in object.instances.iter_mut().zip(placed.instances()) {
                instance.printable = placed.printable();
            }
        }
    }
}

/// Sort the exported objects like the sliced model, which an arrangement orders by packing
/// (`PartPlate.cpp:8381`), and return their stored members in upstream call order
/// (`bbs_3mf.cpp:6689-6718`): layer heights, layer config ranges, brim ear points.
pub(super) fn sort_objects(
    placed: &mut Project,
    model: &mut SavedModel,
    order: &[u32],
    first_copy_backup_id: Option<i32>,
) -> Result<Vec<(String, Vec<u8>)>, SliceError> {
    let ids = placed.objects().iter().map(crate::ProjectObject::id);
    let mut objects: Vec<_> = ids.zip(std::mem::take(&mut model.objects)).collect();
    objects.sort_by_key(|(id, _)| order.iter().position(|sorted| sorted == id));
    model.objects = objects.into_iter().map(|(_, object)| object).collect();
    // `Model.cpp:747-760` numbers the copies when they are written.
    if let Some(first) = first_copy_backup_id {
        let copies = model.objects.iter_mut().filter(|o| o.backup_id.is_none());
        for (object, id) in copies.zip(first..) {
            object.backup_id = Some(id);
        }
    }
    placed.order_objects(order);
    let objects = placed.objects();
    model.cut_information = crate::project::cut_information::write(objects)?;
    let mut members: Vec<_> = crate::project::layer_height_profiles::write(objects)
        .into_iter()
        .collect();
    members.extend(crate::project::layer_config_ranges::write(objects)?);
    members.extend(crate::project::brim_ear_points::write(objects));
    Ok(members)
}

/// The first backup id after those of all loaded objects.
pub(super) fn next_backup_id(project: &Project) -> i32 {
    let loaded = project
        .objects()
        .iter()
        .filter_map(|object| object.backup_id);
    let missing = project
        .objects()
        .iter()
        .filter(|object| object.backup_id.is_none())
        .count();
    loaded.max().unwrap_or(0).max(0) + 1 + missing as i32
}
