use crate::{
    CancelToken, RegionOptions, SliceError,
    project_slice::{
        perimeters::classic::traversal::PreparedPostClassicTraversal,
        region_slices::{RegionSurface, RegionSurfaceKind},
    },
};

use super::surface_type_detection::{PreparedPostSurfaceTypeDetection, PreparedSurfaceTypeObject};

pub(in crate::project_slice) struct PreparedPostFillSurfacePreparation {
    pub(in crate::project_slice) predecessor: Box<PreparedPostClassicTraversal>,
    pub(in crate::project_slice) objects: Vec<PreparedSurfaceTypeObject>,
}

pub(in crate::project_slice) fn prepare(
    prepared: PreparedPostSurfaceTypeDetection,
    cancel: &CancelToken,
) -> Result<PreparedPostFillSurfacePreparation, SliceError> {
    cancel.check()?;
    validate_alignment(&prepared);
    let PreparedPostSurfaceTypeDetection {
        predecessor,
        mut objects,
    } = prepared;
    let spiral_mode = predecessor.resolved.views.full.process.print.spiral_mode.0;
    let traversal_objects = &predecessor.objects;
    crate::parallel::par_for_each_mut_try(&mut objects, cancel, |object_index, object| {
        let input_object = &traversal_objects[object_index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        crate::parallel::par_for_each_mut_try(&mut object.records, cancel, |index, record| {
            if let (Some(record), Some(input)) = (record, &input_object.records[index]) {
                prepare_record(
                    &mut record.fill_surfaces,
                    input_object.region_options(input),
                    spiral_mode,
                );
            }
            Ok(())
        })
    })?;
    Ok(PreparedPostFillSurfacePreparation {
        predecessor,
        objects,
    })
}

pub(in crate::project_slice) fn validate_alignment(prepared: &PreparedPostSurfaceTypeDetection) {
    assert_eq!(prepared.objects.len(), prepared.predecessor.objects.len());
    for (object, traversal) in prepared.objects.iter().zip(&prepared.predecessor.objects) {
        let input_object = &traversal
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        assert_eq!(object.records.len(), input_object.records.len());
        let identity = input_object.identity();
        for (record, input) in object.records.iter().zip(&input_object.records) {
            match (record, input) {
                (Some(_), Some(input)) => {
                    assert_eq!((input.source_object_index, input.transform_index), identity);
                    assert_eq!(input.compatible_region_ids, [input.region_id]);
                }
                (None, None) => {}
                _ => panic!("O18 slots remain aligned with O17 and the Classic prelude"),
            }
        }
    }
}

pub(super) fn prepare_record(
    surfaces: &mut [RegionSurface],
    options: &RegionOptions,
    spiral_mode: bool,
) {
    if !spiral_mode && options.top_shell_layers.0 == 0 {
        for surface in &mut *surfaces {
            if surface.as_parts().0 == RegionSurfaceKind::Top {
                retag(surface, RegionSurfaceKind::Internal);
            }
        }
    }
    if options.bottom_shell_layers.0 == 0 {
        for surface in &mut *surfaces {
            if matches!(
                surface.as_parts().0,
                RegionSurfaceKind::Bottom | RegionSurfaceKind::BottomBridge
            ) {
                retag(surface, RegionSurfaceKind::Internal);
            }
        }
    }
    if !spiral_mode && (options.sparse_infill_density.0 - 100.0).abs() < 1e-4 {
        for surface in surfaces {
            if surface.as_parts().0 == RegionSurfaceKind::Internal {
                retag(surface, RegionSurfaceKind::InternalSolid);
            }
        }
    }
}

fn retag(surface: &mut RegionSurface, kind: RegionSurfaceKind) {
    surface.retag(kind);
}
