use super::{Project, ProjectObject};
use crate::project::cut_information::CutIdentity;

impl Project {
    pub(crate) fn install_cut(
        &mut self,
        object: usize,
        mut replacements: Vec<ProjectObject>,
        is_groove: bool,
    ) {
        if is_groove {
            self.assign_cut_identity(&mut replacements, 0, 0);
        } else if let [upper, lower, pins @ ..] = replacements.as_slice()
            && let ([_, upper_tools @ ..], [_, lower_tools @ ..]) =
                (upper.volumes.as_slice(), lower.volumes.as_slice())
            && !upper_tools.is_empty()
            && upper_tools.len() == lower_tools.len()
            && upper_tools.iter().zip(lower_tools).all(|(upper, lower)| {
                upper.cut_connector.is_some() && upper.cut_connector == lower.cut_connector
            })
        {
            let (count, pin_count) = (upper_tools.len(), pins.len());
            self.assign_cut_identity(&mut replacements, count, pin_count);
        }
        let edits = self.object_edits(object);
        for replacement in &mut replacements {
            replacement.config_edits.clone_from(&edits);
        }
        self.delete_object(object);
        self.objects.extend(replacements);
    }

    fn assign_cut_identity(&self, members: &mut [ProjectObject], count: usize, pin_count: usize) {
        let mut id = u64::from(members[0].id());
        while self
            .objects
            .iter()
            .any(|object| object.cut_identity.is_some_and(|cut| cut.id == id))
        {
            id += 1;
        }
        let identity = CutIdentity::new(id, count, pin_count);
        for member in members {
            member.cut_identity = Some(identity);
        }
    }
}
