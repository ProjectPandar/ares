//! Cache access for the items of one `tbb::parallel_for` loop of `TreeSupport3D.cpp`.
//!
//! `TreeModelVolumes.hpp` lets loop items fill the caches behind a mutex. Here the items of a
//! loop first run side by side on the caches as they are, and an item that needs an entry
//! that is not cached stops. Afterwards the items are finished in their order on the calling
//! thread: a stopped item runs again with the caches themselves, so entries are added and
//! diagnostics are reported exactly as in a serial loop, for any number of threads.

use super::{AvoidanceType, TreeModelVolumes};
use crate::geometry::{ClipperError, Coord, Polygon};
use crate::{CancelToken, SliceError, TreeSupportDiagnostic};

pub(in super::super) trait Volumes {
    type Error: From<ClipperError>;

    fn ceil_radius(&self, radius: Coord, minimum_xy: bool) -> Coord;

    fn next_ceil_radius(&self, radius: Coord, minimum_xy: bool) -> Coord;

    fn bed_area(&self) -> &Polygon;

    fn belt_floor(&self) -> &[[Polygon; 1]];

    fn collision(
        &mut self,
        radius: Coord,
        layer: usize,
        minimum_xy: bool,
    ) -> Result<&[Polygon], Self::Error>;

    fn avoidance(
        &mut self,
        key: (Coord, usize),
        kind: AvoidanceType,
        to_model: bool,
        minimum_xy: bool,
    ) -> Result<&[Polygon], Self::Error>;

    fn wall_restriction(
        &mut self,
        radius: Coord,
        layer: usize,
        minimum_xy: bool,
    ) -> Result<&[Polygon], Self::Error>;

    fn placeable_areas(&mut self, radius: Coord, layer: usize) -> Result<&[Polygon], Self::Error>;

    fn report(&mut self, event: TreeSupportDiagnostic);
}

impl Volumes for TreeModelVolumes<'_> {
    type Error = ClipperError;

    fn ceil_radius(&self, radius: Coord, minimum_xy: bool) -> Coord {
        TreeModelVolumes::ceil_radius(self, radius, minimum_xy)
    }

    fn next_ceil_radius(&self, radius: Coord, minimum_xy: bool) -> Coord {
        TreeModelVolumes::next_ceil_radius(self, radius, minimum_xy)
    }

    fn bed_area(&self) -> &Polygon {
        &self.bed_area
    }

    fn belt_floor(&self) -> &[[Polygon; 1]] {
        &self.belt_floor
    }

    fn collision(
        &mut self,
        radius: Coord,
        layer: usize,
        minimum_xy: bool,
    ) -> Result<&[Polygon], ClipperError> {
        TreeModelVolumes::collision(self, radius, layer, minimum_xy)
    }

    fn avoidance(
        &mut self,
        key: (Coord, usize),
        kind: AvoidanceType,
        to_model: bool,
        minimum_xy: bool,
    ) -> Result<&[Polygon], ClipperError> {
        TreeModelVolumes::avoidance(self, key, kind, to_model, minimum_xy)
    }

    fn wall_restriction(
        &mut self,
        radius: Coord,
        layer: usize,
        minimum_xy: bool,
    ) -> Result<&[Polygon], ClipperError> {
        TreeModelVolumes::wall_restriction(self, radius, layer, minimum_xy)
    }

    fn placeable_areas(&mut self, radius: Coord, layer: usize) -> Result<&[Polygon], ClipperError> {
        TreeModelVolumes::placeable_areas(self, radius, layer)
    }

    fn report(&mut self, event: TreeSupportDiagnostic) {
        TreeModelVolumes::report(self, event);
    }
}

/// The caches as they were when the loop began, for one item.
pub(in super::super) struct Frozen<'v, 'a> {
    volumes: &'v TreeModelVolumes<'a>,
    /// Reported for this item once every item before it is finished.
    diagnostics: Vec<TreeSupportDiagnostic>,
}

pub(in super::super) enum Stop {
    NotCached,
    Geometry(ClipperError),
}

impl From<ClipperError> for Stop {
    fn from(error: ClipperError) -> Self {
        Self::Geometry(error)
    }
}

impl Volumes for Frozen<'_, '_> {
    type Error = Stop;

    fn ceil_radius(&self, radius: Coord, minimum_xy: bool) -> Coord {
        self.volumes.ceil_radius(radius, minimum_xy)
    }

    fn next_ceil_radius(&self, radius: Coord, minimum_xy: bool) -> Coord {
        self.volumes.next_ceil_radius(radius, minimum_xy)
    }

    fn bed_area(&self) -> &Polygon {
        &self.volumes.bed_area
    }

    fn belt_floor(&self) -> &[[Polygon; 1]] {
        &self.volumes.belt_floor
    }

    fn collision(
        &mut self,
        radius: Coord,
        layer: usize,
        minimum_xy: bool,
    ) -> Result<&[Polygon], Stop> {
        self.volumes
            .cached_collision(radius, layer, minimum_xy)
            .ok_or(Stop::NotCached)
    }

    fn avoidance(
        &mut self,
        key: (Coord, usize),
        kind: AvoidanceType,
        to_model: bool,
        minimum_xy: bool,
    ) -> Result<&[Polygon], Stop> {
        self.volumes
            .cached_avoidance(key, kind, to_model, minimum_xy)
            .ok_or(Stop::NotCached)
    }

    fn wall_restriction(
        &mut self,
        radius: Coord,
        layer: usize,
        minimum_xy: bool,
    ) -> Result<&[Polygon], Stop> {
        self.volumes
            .cached_wall_restriction(radius, layer, minimum_xy)
            .ok_or(Stop::NotCached)
    }

    fn placeable_areas(&mut self, radius: Coord, layer: usize) -> Result<&[Polygon], Stop> {
        match self.volumes.cached_placeable_areas(radius, layer) {
            Ok(areas) => Ok(areas),
            // The radius zero miss reads the collision and adds nothing to the caches.
            Err(diagnostic) if radius == 0 => {
                let collision = self
                    .volumes
                    .cached_collision(0, layer, true)
                    .ok_or(Stop::NotCached)?;
                self.diagnostics.extend(diagnostic);
                Ok(collision)
            }
            Err(_) => Err(Stop::NotCached),
        }
    }

    fn report(&mut self, event: TreeSupportDiagnostic) {
        self.diagnostics.push(event);
    }
}

/// One item of a loop. A run that stops on a missing cache entry must leave the item as it
/// was, or in a state from which the next run continues.
pub(in super::super) trait LoopItem {
    fn run<V: Volumes>(&mut self, volumes: &mut V) -> Result<(), V::Error>;
}

pub(in super::super) fn run_items<T: LoopItem + Send>(
    volumes: &mut TreeModelVolumes<'_>,
    items: &mut [T],
    cancel: &CancelToken,
    geometry_error: fn(ClipperError) -> SliceError,
) -> Result<(), SliceError> {
    let shared = &*volumes;
    let attempts =
        crate::parallel::par_map_try(items.iter_mut().collect(), cancel, |item: &mut T| {
            let mut frozen = Frozen {
                volumes: shared,
                diagnostics: Vec::new(),
            };
            let outcome = item.run(&mut frozen);
            Ok((outcome, frozen.diagnostics))
        })?;
    for (item, (outcome, diagnostics)) in items.iter_mut().zip(attempts) {
        if let Err(Stop::NotCached) = outcome {
            item.run(volumes).map_err(geometry_error)?;
            continue;
        }
        if let Some(report) = volumes.tree_support_diagnostic {
            diagnostics.into_iter().for_each(report);
        }
        if let Err(Stop::Geometry(error)) = outcome {
            return Err(geometry_error(error));
        }
    }
    Ok(())
}

pub(in super::super) enum Fallible<E> {
    Volume(E),
    Slice(SliceError),
}

impl<E: From<ClipperError>> From<ClipperError> for Fallible<E> {
    fn from(error: ClipperError) -> Self {
        Self::Volume(E::from(error))
    }
}

impl<E> From<SliceError> for Fallible<E> {
    fn from(error: SliceError) -> Self {
        Self::Slice(error)
    }
}

/// Like [`LoopItem`] for loops that also surface [`SliceError`] (mesh slicing or cancellation).
pub(in super::super) trait SliceLoopItem {
    fn run<V: Volumes>(&mut self, volumes: &mut V) -> Result<(), Fallible<V::Error>>;
}

pub(in super::super) fn run_slice_items<T: SliceLoopItem + Send>(
    volumes: &mut TreeModelVolumes<'_>,
    items: &mut [T],
    cancel: &CancelToken,
    geometry_error: fn(ClipperError) -> SliceError,
) -> Result<(), SliceError> {
    let shared = &*volumes;
    let attempts =
        crate::parallel::par_map_try(items.iter_mut().collect(), cancel, |item: &mut T| {
            let mut frozen = Frozen {
                volumes: shared,
                diagnostics: Vec::new(),
            };
            let outcome = item.run(&mut frozen);
            Ok((outcome, frozen.diagnostics))
        })?;
    for (item, (outcome, diagnostics)) in items.iter_mut().zip(attempts) {
        if let Err(Fallible::Volume(Stop::NotCached)) = outcome {
            match item.run(volumes) {
                Ok(()) => continue,
                Err(Fallible::Volume(error)) => return Err(geometry_error(error)),
                Err(Fallible::Slice(error)) => return Err(error),
            }
        }
        if let Some(report) = volumes.tree_support_diagnostic {
            diagnostics.into_iter().for_each(report);
        }
        match outcome {
            Ok(()) => {}
            Err(Fallible::Volume(Stop::Geometry(error))) => return Err(geometry_error(error)),
            Err(Fallible::Volume(Stop::NotCached)) => unreachable!(),
            Err(Fallible::Slice(error)) => return Err(error),
        }
    }
    Ok(())
}
