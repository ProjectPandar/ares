use super::{Project, Transform3d};
use crate::plater::transformation::{scaling_factor, with_scaling_factor};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum InstanceLabel {
    Loaded(u32),
    Allocated(u32, Option<u32>),
}

/// `ModelInstanceEPrintVolumeState` (`Model.hpp:1408-1415` at v2.5.0-beta `345efec64`): where an
/// instance sits against the print volume. `calc_print_volume_state` never yields `Limited`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InstancePvs {
    Inside,
    PartlyOutside,
    FullyOutside,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectInstance {
    pub(super) object_id: u32,
    pub(super) instance_id: u32,
    /// Loaded plate identity or the ObjectBase ID allocated by a fresh model import.
    pub(super) label: InstanceLabel,
    pub(super) printable: bool,
    pub(super) auto_drop: bool,
    pub(super) transform: Transform3d,
    pub(super) assemble: Option<Box<(Transform3d, [f64; 3])>>,
    /// `ModelInstance::print_volume_state` (`Model.hpp:1430`), `Inside` until the CLI's
    /// `update_print_volume_state` stores it (`Model.hpp:1564`).
    pub(super) print_volume_state: InstancePvs,
    pub(super) skipped: bool,
}

impl Project {
    /// `Plater::priv::has_assmeble_view` (`Plater.cpp:14915-14933`): true when any
    /// instance has an assemble frame or an object has more than one model part.
    pub fn has_assemble_view(&self) -> bool {
        self.objects.iter().any(|object| {
            object
                .instances
                .iter()
                .any(|instance| instance.assemble.is_some())
                || object
                    .volumes
                    .iter()
                    .filter(|volume| volume.volume_type == crate::ProjectVolumeType::ModelPart)
                    .count()
                    > 1
        })
    }

    /// `Plater.cpp:10417-10424`: an instance without an assemble frame copies its transformation.
    pub fn initialize_assemble(&mut self) {
        for object in &mut self.objects {
            initialize_object_assemble(object);
        }
    }

    /// `ModelInstance::update_print_volume_state`'s store (`Model.hpp:1551-1553`).
    pub(crate) fn set_instance_print_volume_state(
        &mut self,
        object: usize,
        instance: usize,
        state: InstancePvs,
    ) {
        self.objects[object].instances[instance].print_volume_state = state;
    }

    /// `OrcaSlicer.cpp:6584-6592`: a skipped instance is not printed; the plate lists it
    /// when it is inside the print volume.
    pub(crate) fn skip_instance(&mut self, object: usize, instance: usize) {
        let instance = &mut self.objects[object].instances[instance];
        instance.printable = false;
        instance.skipped = instance.is_inside_print_volume();
    }
}

impl ProjectInstance {
    fn initialize_assemble(&mut self) -> Option<Transform3d> {
        if self.assemble.is_some() {
            return None;
        }
        let transform = self.transform;
        self.set_assemble((transform, [0.0; 3]));
        Some(transform)
    }

    pub(crate) fn new(
        identity: [u32; 3],
        printable: bool,
        auto_drop: bool,
        transform: Transform3d,
    ) -> Self {
        Self {
            object_id: identity[0],
            instance_id: identity[1],
            label: InstanceLabel::Loaded(identity[2]),
            printable,
            auto_drop,
            transform,
            assemble: None,
            print_volume_state: InstancePvs::Inside,
            skipped: false,
        }
    }

    /// The instance `ModelObject::add_instance(const ModelInstance&)` puts on a
    /// split copy: it has no saved label, and the new object drops automatically.
    pub(in crate::project) fn into_split_copy(self, identity: [u32; 3]) -> Self {
        Self {
            object_id: identity[0],
            instance_id: identity[1],
            label: InstanceLabel::Allocated(identity[2], None),
            auto_drop: true,
            ..self
        }
    }

    pub(in crate::project) fn set_auto_drop(&mut self, auto_drop: bool) {
        self.auto_drop = auto_drop;
    }

    /// `ModelInstance(ModelObject*, const ModelInstance&)` (`Model.hpp:1569-1576`): copies the
    /// transformation, assemble frame, printable flag and object auto-drop, resets the print-volume
    /// state to Inside, and gives the copy a fresh identity.
    pub(crate) fn copy_with_identity(&self, identity: [u32; 3]) -> Self {
        Self {
            object_id: identity[0],
            instance_id: identity[1],
            label: InstanceLabel::Loaded(identity[2]),
            printable: self.printable,
            auto_drop: self.auto_drop,
            transform: self.transform,
            assemble: self.assemble.clone(),
            print_volume_state: InstancePvs::Inside,
            skipped: false,
        }
    }

    pub(crate) fn unassigned(
        identity: [u32; 3],
        printable: bool,
        auto_drop: bool,
        transform: Transform3d,
        saved_identify_id: Option<u32>,
    ) -> Self {
        Self {
            object_id: identity[0],
            instance_id: identity[1],
            label: InstanceLabel::Allocated(identity[2], saved_identify_id),
            printable,
            auto_drop,
            transform,
            assemble: None,
            print_volume_state: InstancePvs::Inside,
            skipped: false,
        }
    }

    pub fn object_id(&self) -> u32 {
        self.object_id
    }

    pub fn instance_id(&self) -> u32 {
        self.instance_id
    }

    pub fn loaded_label_id(&self) -> Option<u32> {
        match self.label {
            InstanceLabel::Loaded(id) => Some(id),
            InstanceLabel::Allocated(..) => None,
        }
    }

    /// Plate routing and edits retain the saved ID even when it is not a loaded label.
    pub fn saved_identify_id(&self) -> Option<u32> {
        match self.label {
            InstanceLabel::Loaded(id) => Some(id),
            InstanceLabel::Allocated(_, saved_id) => saved_id,
        }
    }

    /// The 3MF writer's instance `identify_id` when loaded IDs are kept:
    /// the saved label when non-zero, otherwise the allocated ObjectBase ID.
    pub fn identify_id(&self) -> u32 {
        self.saved_identify_id()
            .filter(|&id| id != 0)
            .unwrap_or_else(|| self.labeled_id())
    }

    pub(crate) fn labeled_id(&self) -> u32 {
        match self.label {
            InstanceLabel::Loaded(id) | InstanceLabel::Allocated(id, _) => id,
        }
    }

    /// Assigns the runtime loaded label (`ModelInstance::loaded_id`, `Model.hpp:1427`).
    pub(crate) fn set_loaded_label(&mut self, id: u32) {
        self.label = InstanceLabel::Loaded(id);
    }
    /// A repeated saved label in the window session takes a fresh number for
    /// both its label and its saved id (`Model.hpp:1438-1448`).
    pub(crate) fn set_unique_label(&mut self, id: u32) {
        self.label = InstanceLabel::Allocated(id, Some(id));
    }

    pub fn printable(&self) -> bool {
        self.printable
    }

    /// Named by `--skip-objects` and inside the print volume (`OrcaSlicer.cpp:6584-6592`).
    pub(crate) fn skipped(&self) -> bool {
        self.skipped
    }

    /// `ModelInstance::is_printable()` (`Model.hpp:1514`): printable and inside the print volume.
    /// `ModelObject::printable` is always true here: the 3MF import sets only the instance's flag
    /// (`bbs_3mf.cpp:4397, 4429, 4448`).
    pub(crate) fn is_printable(&self) -> bool {
        self.printable && self.is_inside_print_volume()
    }

    pub(crate) fn print_volume_state(&self) -> InstancePvs {
        self.print_volume_state
    }

    pub(crate) fn is_inside_print_volume(&self) -> bool {
        self.print_volume_state == InstancePvs::Inside
    }

    pub fn auto_drop(&self) -> bool {
        self.auto_drop
    }

    pub fn transform(&self) -> Transform3d {
        self.transform
    }

    pub(crate) fn set_assemble(&mut self, state: (Transform3d, [f64; 3])) {
        *self
            .assemble
            .get_or_insert_with(|| Box::new(state))
            .as_mut() = state;
    }

    pub fn assemble(&self) -> Option<(Transform3d, [f64; 3])> {
        self.assemble.as_deref().copied()
    }

    pub(crate) fn set_assemble_transform(&mut self, transform: Transform3d) {
        let offset = self
            .assemble
            .as_deref()
            .map_or([0.0; 3], |(_, offset)| *offset);
        self.set_assemble((transform, offset));
    }
}

impl Project {
    pub(crate) fn set_assemble_transform(
        &mut self,
        object: usize,
        instance: usize,
        transform: Transform3d,
    ) {
        self.objects[object].instances[instance].set_assemble_transform(transform);
    }

    pub(crate) fn assemble_transform(&self, object: usize, instance: usize) -> Transform3d {
        let instance = &self.objects[object].instances[instance];
        instance
            .assemble()
            .map_or_else(|| instance.transform(), |(transform, _)| transform)
    }

    /// `Selection::scale_and_translate` (`Selection.cpp:1675-1679`): the scaled instance's
    /// assemble transformation gets its new scaling factor, initialized to identity + factor
    /// when the instance was not assemble-initialized yet.
    pub(crate) fn update_instance_assemble_scaling(
        &mut self,
        object: usize,
        instance: usize,
        transform: Transform3d,
    ) {
        let scaling = scaling_factor(transform);
        let placed = &mut self.objects[object].instances[instance];
        let (assemble, offset) = placed
            .assemble()
            .unwrap_or((Transform3d::IDENTITY, [0.0; 3]));
        placed.set_assemble((with_scaling_factor(assemble, scaling), offset));
    }
}

/// Copies the instance transformation into the assemble frame of each uninitialized instance.
fn initialize_object_assemble(object: &mut super::ProjectObject) {
    for (index, instance) in object.instances.iter_mut().enumerate() {
        let transform = instance.initialize_assemble();
        if let (Some(transform), Some(imported)) =
            (transform, object.import_instances.get_mut(index))
        {
            imported.set_assemble((transform, [0.0; 3]));
        }
    }
}
