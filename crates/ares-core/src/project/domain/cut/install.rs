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
        if let Some(identity) = identity
            && identity.id != 0
        {
            for object in &mut self.objects {
                if let Some(existing) = object.cut_identity
                    && existing.id == identity.id
                    && existing != identity
                {
                    object.cut_identity = Some(identity);
                }
            }
        }
    }
}
