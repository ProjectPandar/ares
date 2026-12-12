//! The object menu's "Printable" and "Auto Drop" check items in both
//! menu bodies: the object menu toggles
//! (`MenuFactory::append_menu_item_printable` / `append_menu_item_auto_drop`,
//! `GUI_Factories.cpp:998-1042` → `ObjectList::toggle_printable_state` /
//! `ObjectList::toggle_auto_drop`, `GUI_ObjectList.cpp:7172-7266`) and
//! the multi-selection menu setters
//! (`MenuFactory::append_menu_item_set_printable` /
//! `append_menu_item_set_auto_drop`, `GUI_Factories.cpp:2640-2691` →
//! `Selection::set_printable` / `Selection::set_auto_drop`,
//! `Selection.cpp:606-685`). See
//! `docs/architecture/2026-12-12-plater-printable-auto-drop.md`.

use super::PlaterSession;
use crate::SliceError;

fn refused(what: String) -> SliceError {
    SliceError::InvalidInput(what)
}

impl PlaterSession {
    /// `ObjectList::toggle_printable_state` for one target: the new value
    /// negates the target instance's flag (instance 0 for an object
    /// item). An object item (`instance` is `None`) sets every instance
    /// of the object; an instance item sets only itself.
    pub fn toggle_printable(
        &mut self,
        object: usize,
        instance: Option<usize>,
    ) -> Result<(), SliceError> {
        let item = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| refused(format!("there is no object {object}")))?;
        let instances = item.instances();
        if instances.is_empty() {
            return Err(refused(format!("object {object} has no instances")));
        }
        let read_instance = match instance {
            Some(instance) if instance < instances.len() => instance,
            Some(instance) => {
                return Err(refused(format!(
                    "object {object} has no instance {instance}"
                )));
            }
            None => 0,
        };
        let value = !instances[read_instance].printable();
        match instance {
            Some(instance) => self.project.set_instance_printable(object, instance, value),
            None => self.project.set_object_printable(object, value),
        }
        Ok(())
    }

    /// `Selection::set_printable`: every instance of every selected
    /// object takes `value`.
    pub fn set_printable(&mut self, objects: &[usize], value: bool) -> Result<(), SliceError> {
        for &object in objects {
            if self.project.objects().get(object).is_none() {
                return Err(refused(format!("there is no object {object}")));
            }
        }
        for &object in objects {
            self.project.set_object_printable(object, value);
        }
        Ok(())
    }

    /// `ObjectList::toggle_auto_drop`: the new value negates
    /// `Selection::get_auto_drop` (false when any selected object has
    /// Auto-Drop off); every instance of every selected object takes it
    /// (the per-instance carrier of the one shared object flag), and
    /// enabling Auto-Drop grounds each selected object
    /// (`ModelObject::ensure_on_bed`, `Model.cpp:1896-1921`).
    pub fn toggle_auto_drop(&mut self, objects: &[usize]) -> Result<(), SliceError> {
        for &object in objects {
            if self.project.objects().get(object).is_none() {
                return Err(refused(format!("there is no object {object}")));
            }
        }
        let value = !objects.iter().all(|&object| {
            self.project.objects()[object]
                .instances()
                .first()
                .is_none_or(crate::ProjectInstance::auto_drop)
        });
        for &object in objects {
            self.project.set_object_auto_drop(object, value);
        }
        if value {
            self.project.ensure_objects_on_bed(objects);
        }
        Ok(())
    }

    /// `Selection::set_auto_drop`: every instance of every selected
    /// object takes `value`, with no grounding.
    pub fn set_auto_drop(&mut self, objects: &[usize], value: bool) -> Result<(), SliceError> {
        for &object in objects {
            if self.project.objects().get(object).is_none() {
                return Err(refused(format!("there is no object {object}")));
            }
        }
        for &object in objects {
            self.project.set_object_auto_drop(object, value);
        }
        Ok(())
    }
}
