//! Assemble (`ObjectList::merge(true)`, `GUI_ObjectList.cpp:3132-3363`).

use super::PlaterSession;
use super::plate_list::InstanceKey;
use super::session::Model;
use crate::SliceError;

impl PlaterSession {
    /// Merge the selected object rows and instance rows into one `Assembly` object
    /// (`docs/architecture/web-plate-assemble.md`).
    pub fn assemble(
        &mut self,
        objects: &[usize],
        instances: &[InstanceKey],
    ) -> Result<(), SliceError> {
        let identify = self.next_identify_id();
        self.project
            .assemble_selection(objects, instances, identify)?;
        self.plates.reload_all_objects(&Model(&mut self.project));
        self.arrange_orders.retain(|&(object_id, instance_id), _| {
            self.project.objects().iter().any(|object| {
                object.id() == object_id
                    && object
                        .instances()
                        .iter()
                        .any(|instance| instance.instance_id() == instance_id)
            })
        });
        Ok(())
    }
}
