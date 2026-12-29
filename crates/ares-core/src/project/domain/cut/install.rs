use super::{Project, ProjectObject};
use crate::project::cut_information::{CutIdentity, CutIdentityUpdate};

impl Project {
    pub(crate) fn install_cut(
        &mut self,
        object: usize,
        mut replacements: Vec<ProjectObject>,
        update: CutIdentityUpdate,
    ) {
        let source = self
            .objects
            .get(object)
            .and_then(ProjectObject::cut_identity);
        let identity = CutIdentity::after_cut(source, update);
        for replacement in &mut replacements {
            replacement.cut_identity = identity;
        }
        self.delete_object(object);
        self.objects.extend(replacements);
        let Some(identity) = identity.filter(|identity| identity.id != 0) else {
            return;
        };
        for object in &mut self.objects {
            let synchronize = object
                .cut_identity
                .is_some_and(|existing| existing.id == identity.id && existing != identity);
            if synchronize {
                object.cut_identity = Some(identity);
            }
        }
    }
}
