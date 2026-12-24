use crate::{
    ProjectVolumeType, RegionOptions,
    geometry::{ExPolygon, Polygon},
};

pub(super) mod complex;
mod convert;
pub(super) mod interlocking;
pub(super) mod painted;
mod range_lookup;

use super::{
    layers::PlannedPrintObject,
    volume_bounds::{BoundedPrintObject, VolumeBound, VolumeOccurrenceId},
    volume_regions::{VolumeRegion, VolumeRegionGraph, VolumeRegionRange},
};

mod volume_impl;

#[derive(Clone)]
pub(super) struct VolumeSlices {
    pub(super) source_volume_index: usize,
    pub(super) occurrence_id: VolumeOccurrenceId,
    pub(super) volume_type: ProjectVolumeType,
    pub(super) layers: Vec<Vec<ExPolygon>>,
}

impl VolumeSlices {}

#[derive(Clone)]
pub(super) struct PostRegionPrintObject {
    pub(super) plan: PlannedPrintObject,
    pub(super) volume_slices: Vec<VolumeSlices>,
    pub(super) regions: Vec<PostRegion>,
}

impl PostRegionPrintObject {
    pub(super) fn as_parts(&self) -> (&PlannedPrintObject, &[VolumeSlices], &[PostRegion]) {
        (&self.plan, &self.volume_slices, &self.regions)
    }
}

#[derive(Clone)]
pub(super) struct PostRegion {
    pub(super) id: usize,
    pub(super) options: RegionOptions,
    pub(super) gradient_volume_id: Option<usize>,
    pub(super) layers: Vec<RegionLayer>,
}

#[derive(Clone)]
pub(super) struct RegionLayer {
    pub(super) surfaces: Vec<RegionSurface>,
}

impl RegionLayer {
    pub(super) fn surfaces(&self) -> &[RegionSurface] {
        &self.surfaces
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum RegionSurfaceKind {
    Top = 0,
    Bottom = 1,
    BottomBridge = 2,
    Internal = 4,
    InternalSolid = 5,
    InternalBridge = 6,
    InternalVoid = 8,
}

impl RegionSurfaceKind {
    pub(super) const fn is_bridge(self) -> bool {
        match self {
            Self::BottomBridge | Self::InternalBridge => true,
            Self::Top
            | Self::Bottom
            | Self::Internal
            | Self::InternalSolid
            | Self::InternalVoid => false,
        }
    }
}

#[derive(Clone)]
pub(super) struct RegionSurface {
    kind: RegionSurfaceKind,
    expolygon: ExPolygon,
    thickness: f64,
    thickness_layers: u16,
    bridge_angle: f64,
    extra_perimeters: u16,
}

#[derive(Clone, Copy)]
pub(super) struct SurfaceLoad {
    pub(super) thickness: f64,
    pub(super) thickness_layers: u16,
    pub(super) bridge_angle: f64,
    pub(super) extra_perimeters: u16,
}

impl RegionSurface {
    pub(super) fn new(kind: RegionSurfaceKind, expolygon: ExPolygon) -> Self {
        Self {
            kind,
            expolygon,
            thickness: -1.0,
            thickness_layers: 1,
            bridge_angle: -1.0,
            extra_perimeters: 0,
        }
    }

    pub(super) fn from_loaded(
        kind: RegionSurfaceKind,
        expolygon: ExPolygon,
        load: SurfaceLoad,
    ) -> Self {
        Self {
            kind,
            expolygon,
            thickness: load.thickness,
            thickness_layers: load.thickness_layers,
            bridge_angle: load.bridge_angle,
            extra_perimeters: load.extra_perimeters,
        }
    }

    pub(super) fn internal(expolygon: ExPolygon) -> Self {
        Self::new(RegionSurfaceKind::Internal, expolygon)
    }

    pub(super) fn clone_with_kind(&self, kind: RegionSurfaceKind) -> Self {
        let mut surface = self.clone();
        surface.kind = kind;
        surface
    }

    pub(super) fn clone_with_expolygon(&self, expolygon: ExPolygon) -> Self {
        Self {
            expolygon,
            kind: self.kind,
            thickness: self.thickness,
            thickness_layers: self.thickness_layers,
            bridge_angle: self.bridge_angle,
            extra_perimeters: self.extra_perimeters,
        }
    }

    pub(super) fn retag(&mut self, kind: RegionSurfaceKind) {
        self.kind = kind;
    }

    /// In-place expolygon access for `hole_to_polyhole::transform`
    /// (`PrintObject.cpp:285-292` writes `polyhole.points` into the
    /// region surface hole, preserving the rest of the surface).
    pub(super) fn expolygon_mut(&mut self) -> &mut ExPolygon {
        &mut self.expolygon
    }

    pub(super) fn take_expolygon(&mut self) -> ExPolygon {
        std::mem::replace(
            &mut self.expolygon,
            ExPolygon::new(Polygon::new(Vec::new()), Vec::new()),
        )
    }

    pub(super) fn set_bridge_angle(&mut self, bridge_angle: f64) {
        self.bridge_angle = bridge_angle;
    }
    pub(super) fn set_thickness(&mut self, thickness: f64) {
        self.thickness = thickness;
    }

    pub(super) fn set_thickness_layers(&mut self, thickness_layers: u16) {
        self.thickness_layers = thickness_layers;
    }

    pub(super) fn as_parts(&self) -> (RegionSurfaceKind, &ExPolygon, f64, u16, f64, u16) {
        (
            self.kind,
            &self.expolygon,
            self.thickness,
            self.thickness_layers,
            self.bridge_angle,
            self.extra_perimeters,
        )
    }

    pub(super) fn into_parts(self) -> (RegionSurfaceKind, ExPolygon, f64, u16, f64, u16) {
        (
            self.kind,
            self.expolygon,
            self.thickness,
            self.thickness_layers,
            self.bridge_angle,
            self.extra_perimeters,
        )
    }
}

pub(super) struct PendingRegionSlices {
    output: PostRegionPrintObject,
    working_slices: Vec<VolumeSlices>,
    bounds: Vec<VolumeBound>,
    volume_regions: Vec<VolumeRegionRange>,
    complex_layer_indices: Vec<usize>,
}

impl PendingRegionSlices {
    pub(super) fn into_parts(
        self,
    ) -> (
        PostRegionPrintObject,
        Vec<VolumeSlices>,
        Vec<VolumeBound>,
        Vec<VolumeRegionRange>,
        Vec<usize>,
    ) {
        (
            self.output,
            self.working_slices,
            self.bounds,
            self.volume_regions,
            self.complex_layer_indices,
        )
    }
}

pub(super) fn prepare_region_slices(
    bounded: BoundedPrintObject,
    graph: VolumeRegionGraph,
) -> PendingRegionSlices {
    let (plan, volumes, bounds) = bounded.into_parts();
    let mut working_slices = volumes.into_iter().map(convert::volume).collect::<Vec<_>>();
    working_slices.sort_by_key(|volume| volume.occurrence_id);
    // `PrintObjectSlice.cpp:557-577` tests volume intersections on every layer, so only
    // objects with several model parts need every layer kept; negative volumes only use
    // the first layer (`PrintObjectSlice.cpp:676-693`).
    let model_parts = working_slices
        .iter()
        .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
        .count();
    let volume_slices = working_slices
        .iter()
        .map(|volume| VolumeSlices {
            source_volume_index: volume.source_volume_index,
            occurrence_id: volume.occurrence_id,
            volume_type: volume.volume_type,
            layers: if volume.volume_type == ProjectVolumeType::ModelPart && model_parts > 1 {
                volume.layers.clone()
            } else {
                volume.layers.first().cloned().into_iter().collect()
            },
        })
        .collect();
    let VolumeRegionGraph {
        all_regions,
        ranges: volume_regions,
    } = graph;
    let layer_count = plan.layers.len();
    let regions = all_regions
        .into_iter()
        .enumerate()
        .map(|(id, region)| PostRegion {
            id,
            options: region.options,
            gradient_volume_id: region.gradient_volume_id,
            layers: (0..layer_count)
                .map(|_| RegionLayer {
                    surfaces: Vec::new(),
                })
                .collect(),
        })
        .collect();
    let mut output = PostRegionPrintObject {
        plan,
        volume_slices,
        regions,
    };
    let mut complex_layer_indices = Vec::new();
    // PrintObjectSlice.cpp:340–359: region boxes stay in the pre-rotation frame.
    let bbox_z_in_layer_frame = output.plan.belt_slice.is_none();

    for layer_index in 0..layer_count {
        let z = output.plan.layers[layer_index].slice_z as f32;
        let records = records_at_z(&volume_regions, f64::from(z));
        match records {
            [] => {}
            [record] => {
                if record.kind == ProjectVolumeType::ModelPart {
                    move_layer(&mut output, &mut working_slices, record, layer_index);
                }
            }
            records => {
                if !bbox_z_in_layer_frame
                    && records
                        .iter()
                        .filter(|record| record.kind == ProjectVolumeType::ModelPart)
                        .nth(1)
                        .is_some()
                {
                    complex_layer_indices.push(layer_index);
                    continue;
                }
                let bbox_z = bbox_z_in_layer_frame.then_some(z);
                let active = |record: &VolumeRegion| {
                    bbox_z.is_none_or(|z| bounds[record.bound_index].bbox().contains_z(z))
                };
                let Some(first_index) = records
                    .iter()
                    .enumerate()
                    .find(|record| {
                        record.1.kind == ProjectVolumeType::ModelPart && active(record.1)
                    })
                    .map(|(index, _)| index)
                else {
                    continue;
                };
                let complex = (first_index + 1..records.len()).any(|record_index| {
                    let record = &records[record_index];
                    active(record)
                        && overlaps_active_predecessor(
                            records,
                            &bounds,
                            first_index,
                            record_index,
                            bbox_z,
                        )
                });
                if complex {
                    complex_layer_indices.push(layer_index);
                    continue;
                }
                for record in records[first_index..]
                    .iter()
                    .filter(|record| record.kind == ProjectVolumeType::ModelPart && active(record))
                {
                    move_layer(&mut output, &mut working_slices, record, layer_index);
                }
            }
        }
    }

    PendingRegionSlices {
        output,
        working_slices,
        bounds,
        volume_regions,
        complex_layer_indices,
    }
}

pub(super) fn records_at_z(ranges: &[VolumeRegionRange], z: f64) -> &[VolumeRegion] {
    let index = ranges.partition_point(|range| range.max_z <= z);
    &ranges[index].volume_regions
}

fn move_layer(
    output: &mut PostRegionPrintObject,
    working_slices: &mut [VolumeSlices],
    record: &VolumeRegion,
    layer_index: usize,
) {
    let volume = volume_by_occurrence_mut(working_slices, record.occurrence_id);
    let expolygons = std::mem::take(&mut volume.layers[layer_index]);
    let region_id = record
        .region_id
        .expect("printable record must own a region");
    output.regions[region_id].layers[layer_index]
        .surfaces
        .extend(expolygons.into_iter().map(RegionSurface::internal));
}

fn volume_by_occurrence_mut(
    volumes: &mut [VolumeSlices],
    occurrence_id: VolumeOccurrenceId,
) -> &mut VolumeSlices {
    let index = volumes
        .binary_search_by_key(&occurrence_id, |volume| volume.occurrence_id)
        .expect("region record must retain a physical carrier");
    &mut volumes[index]
}

fn overlaps_active_predecessor(
    records: &[VolumeRegion],
    bounds: &[VolumeBound],
    first_index: usize,
    record_index: usize,
    bbox_z: Option<f32>,
) -> bool {
    let current = bounds[records[record_index].bound_index].bbox();
    records[first_index..record_index].iter().any(|record| {
        let predecessor = bounds[record.bound_index].bbox();
        bbox_z.is_none_or(|z| predecessor.contains_z(z)) && current.intersects_xy(predecessor)
    })
}
