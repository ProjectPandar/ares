use crate::SliceError;
use crate::project_slice::support_material::{SupportExtrusionEntity, SupportExtrusionPath};

use super::{check_no_extrusion, fill_role, polyline, single_path, unsupported};
use crate::project_slice::slicedata::model::{SliceDataEntity, SliceDataPath};

fn support_path(path: &SliceDataPath) -> Result<SupportExtrusionPath, SliceError> {
    check_no_extrusion(path)?;
    Ok(SupportExtrusionPath::from_loaded(
        polyline(path),
        fill_role(path.role)?,
        (path.mm3_per_mm, path.width, path.height),
        true,
    ))
}

fn support_entities(
    entity: &SliceDataEntity,
    field: &str,
) -> Result<Vec<SupportExtrusionEntity>, SliceError> {
    match entity {
        SliceDataEntity::Path(paths) => {
            let path = single_path(paths, field, "ExtrusionEntity.hpp:551-580")?;
            Ok(vec![SupportExtrusionEntity::Path(support_path(path)?)])
        }
        SliceDataEntity::MultiPath(paths) => Ok(vec![SupportExtrusionEntity::MultiPath(
            paths
                .iter()
                .map(support_path)
                .collect::<Result<Vec<_>, _>>()?,
        )]),
        SliceDataEntity::Loop { paths, .. } => {
            if let [path] = paths.as_slice() {
                Ok(vec![SupportExtrusionEntity::Loop(support_path(path)?)])
            } else {
                Ok(vec![SupportExtrusionEntity::MultiPath(
                    paths
                        .iter()
                        .map(support_path)
                        .collect::<Result<Vec<_>, _>>()?,
                )])
            }
        }
        SliceDataEntity::Collection { no_sort, entities } => {
            let mut children = Vec::new();
            for child in entities {
                children.extend(support_entities(child, field)?);
            }
            if *no_sort {
                Ok(vec![SupportExtrusionEntity::NoSort(children)])
            } else {
                Ok(children)
            }
        }
    }
}

pub(in crate::project_slice::slicedata::load) fn support_fills(
    value: &SliceDataEntity,
) -> Result<Vec<SupportExtrusionEntity>, SliceError> {
    let SliceDataEntity::Collection { no_sort, entities } = value else {
        return Err(unsupported(
            "slicedata field 'support_fills' must be a collection (Print.cpp:6760-6820)",
        ));
    };
    let mut out = Vec::new();
    for entity in entities {
        out.extend(support_entities(entity, "support_fills")?);
    }
    if *no_sort {
        Ok(vec![SupportExtrusionEntity::NoSort(out)])
    } else {
        Ok(out)
    }
}
