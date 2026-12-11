use super::super::super::PackagePath;
use super::{PREVIEW_REFERENCES, SMALL_PREVIEW};
use crate::SliceError;
use crate::project::export::deferred;

// Unsliced CLI export reuses loaded plate previews (OrcaSlicer.cpp:7877-7915,
// :8081, :8383-8405): admit them and the inert cut record through the shared
// saved-assets loader. The small companion is regenerated from the primary
// and plate_1.json is slice-result metadata the unsliced writer omits.
pub(in crate::project::export) fn unsliced_admitted<'a>(
    additional: impl Iterator<Item = &'a PackagePath>,
) -> Result<Vec<PackagePath>, SliceError> {
    let mut admitted = Vec::new();
    for path in additional {
        let name = path.as_str();
        if name == SMALL_PREVIEW || name == "Metadata/plate_1.json" {
            continue;
        }
        if PREVIEW_REFERENCES.iter().any(|(_, entry)| *entry == name)
            || name == crate::project::cut_information::PATH
        {
            admitted.push(path.clone());
        } else {
            return Err(deferred("additional saved archive members"));
        }
    }
    Ok(admitted)
}
