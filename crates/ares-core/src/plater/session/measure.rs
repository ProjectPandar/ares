//! Measure tool session state: selected features and per-picked-volume partition
//! caches (`GLGizmoMeasure` / `Measure::Measuring`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::measure::{Measuring, SurfaceFeature, Vec3};
use crate::{Point3d, SliceError, Transform3d};

use crate::plater::selection::{SelectionKey, instance_frame};
use crate::plater::{SelectionFrame, SelectionMode};

use super::PlaterSession;

mod assembly_actions;
#[path = "measure/assembly_rules.rs"]
mod assembly_rules;
mod fingerprint;
mod scale;
mod select;
#[cfg(test)]
mod tests;
mod view;
#[path = "measure/view_facts.rs"]
mod view_facts;

pub(super) const MM_TO_IN: f64 = 0.0393700787;

pub(super) type VolumeKey = (usize, usize, usize);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeasureMode {
    #[default]
    OnlyMeasure,
    OnlyAssembly,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AssemblyMode {
    #[default]
    FaceFace,
    PointPoint,
}
pub(super) type Outline = Vec<Vec<Vec3>>;

#[derive(Clone, Debug)]
pub(super) struct PlaneOverlay {
    pub(super) outline: Outline,
    pub(super) triangles: Vec<[Vec3; 3]>,
}

#[derive(Default)]
pub(crate) struct MeasureState {
    pub(super) frame: SelectionFrame,
    pub(super) caches: BTreeMap<VolumeKey, VolumeCache>,
    pub(super) selected: [Option<Selection>; 2],
    pub(super) use_inches: bool,
    pub(super) selection_mode: SelectionMode,
    pub(super) mode: MeasureMode,
    pub(super) assembly_mode: AssemblyMode,
    pub(super) wrong_feature: bool,
    pub(super) allowed: Option<BTreeSet<VolumeKey>>,
    pub(super) fingerprint: u64,
    pub(super) reset_tip: bool,
}

pub(super) struct VolumeCache {
    pub(super) measuring: Measuring<'static>,
    pub(super) base: Transform3d,
    pub(super) world: Transform3d,
}

#[derive(Clone)]
pub(super) struct Selection {
    pub(super) is_center: bool,
    pub(super) source: SurfaceFeature,
    pub(super) feature: SurfaceFeature,
    pub(super) volume: Option<VolumeKey>,
    pub(super) overlay: Option<PlaneOverlay>,
}

impl MeasureState {
    fn clear_features(&mut self) {
        self.selected = [None, None];
        self.reset_tip = false;
        self.wrong_feature = false;
    }

    fn clear_all(&mut self) {
        self.clear_features();
        self.caches.clear();
    }

    fn sync(&mut self, project: &crate::Project) {
        let fingerprint = fingerprint::project_fingerprint(project, self.frame);
        if fingerprint != self.fingerprint {
            self.clear_all();
            self.fingerprint = fingerprint;
        }
    }
}

fn parse_selection(
    project: &crate::Project,
    values: &[u32],
) -> Result<BTreeSet<VolumeKey>, SliceError> {
    if !values.len().is_multiple_of(3) {
        return Err(SliceError::InvalidInput(
            "measure selection must be object/instance/volume triples".into(),
        ));
    }
    let mut set = BTreeSet::new();
    for &[object, instance, volume] in values.as_chunks::<3>().0 {
        let key = (object as usize, instance as usize, volume as usize);
        let valid = project
            .objects()
            .get(key.0)
            .and_then(|o| o.instances().get(key.1).map(|_| o))
            .and_then(|o| o.volumes().get(key.2))
            .is_some();
        if !valid {
            return Err(SliceError::InvalidInput(format!(
                "measure selection {}/{}/{} does not exist",
                key.0, key.1, key.2
            )));
        }
        set.insert(key);
    }
    Ok(set)
}

impl PlaterSession {
    pub(super) fn measure_snapshot(&self) -> Value {
        view::snapshot(&self.measure)
    }

    /// The instance matrix of the view the tool is opened in (`GLVolume::world_matrix`, `Selection.cpp:1283-1343`).
    pub(super) fn measured_instance(&self, object: usize, instance: usize) -> Transform3d {
        instance_frame(
            &self.project,
            SelectionKey {
                object,
                volume: 0,
                instance,
            },
            self.measure.frame,
        )
    }

    /// Writes the matrix that `measured_instance` reads (`GLCanvas3D::do_move`, `GLCanvas3D.cpp:5812-5820`).
    pub(super) fn set_measured_instance(&mut self, target: VolumeKey, matrix: Transform3d) {
        match self.measure.frame {
            SelectionFrame::Prepare => {
                self.project
                    .set_instance_transform(target.0, target.1, matrix);
            }
            SelectionFrame::Assemble => {
                self.project
                    .set_assemble_transform(target.0, target.1, matrix);
            }
        }
    }

    fn measure_cache(&mut self, key: VolumeKey) -> Result<&mut VolumeCache, SliceError> {
        if !self.measure.caches.contains_key(&key) {
            let frame = self.measure.frame;
            let cache = build_cache(&self.project, key, frame)?;
            self.measure.caches.insert(key, cache);
        }
        Ok(self.measure.caches.get_mut(&key).unwrap())
    }

    fn measure_allows(&self, key: VolumeKey) -> bool {
        self.measure
            .allowed
            .as_ref()
            .is_some_and(|allowed| allowed.contains(&key))
    }

    pub fn measure_open(
        &mut self,
        selected: &[u32],
        use_inches: bool,
        mode: SelectionMode,
        frame: SelectionFrame,
    ) -> Result<String, SliceError> {
        let allowed = parse_selection(&self.project, selected)?;
        self.measure.clear_all();
        self.measure.allowed = Some(allowed);
        self.measure.use_inches = use_inches;
        self.measure.selection_mode = mode;
        self.measure.frame = frame;
        self.measure.mode = MeasureMode::OnlyMeasure;
        self.measure.assembly_mode = AssemblyMode::FaceFace;
        self.measure.fingerprint = fingerprint::project_fingerprint(&self.project, frame);
        Ok(self.measure_snapshot().to_string())
    }

    pub fn measure_set_selection(
        &mut self,
        selected: &[u32],
        mode: SelectionMode,
    ) -> Result<String, SliceError> {
        let allowed = parse_selection(&self.project, selected)?;
        self.measure.caches.retain(|key, _| allowed.contains(key));
        self.measure.allowed = Some(allowed);
        self.measure.selection_mode = mode;
        Ok(self.measure_snapshot().to_string())
    }

    pub fn assemble_open(
        &mut self,
        selected: &[u32],
        use_inches: bool,
        mode: SelectionMode,
        frame: SelectionFrame,
    ) -> Result<String, SliceError> {
        let allowed = parse_selection(&self.project, selected)?;
        self.measure.clear_all();
        self.measure.allowed = Some(allowed);
        self.measure.use_inches = use_inches;
        self.measure.selection_mode = mode;
        self.measure.frame = frame;
        self.measure.mode = MeasureMode::OnlyAssembly;
        self.measure.assembly_mode = AssemblyMode::FaceFace;
        self.measure.fingerprint = fingerprint::project_fingerprint(&self.project, frame);
        Ok(self.measure_snapshot().to_string())
    }

    pub fn assemble_set_selection(
        &mut self,
        selected: &[u32],
        mode: SelectionMode,
    ) -> Result<String, SliceError> {
        let allowed = parse_selection(&self.project, selected)?;
        self.measure.caches.retain(|key, _| allowed.contains(key));
        self.measure.allowed = Some(allowed);
        self.measure.selection_mode = mode;
        Ok(self.measure_snapshot().to_string())
    }

    pub fn assemble_set_mode(&mut self, mode: AssemblyMode) -> String {
        self.measure.sync(&self.project);
        self.measure.assembly_mode = mode;
        self.measure.clear_features();
        self.measure_snapshot().to_string()
    }

    pub fn measure_close(&mut self) {
        self.measure.clear_all();
        self.measure.allowed = None;
        self.measure.frame = SelectionFrame::Prepare;
        self.measure.reset_tip = false;
    }

    pub fn measure_state(&mut self) -> String {
        self.measure.sync(&self.project);
        self.measure_snapshot().to_string()
    }

    pub fn measure_set_inches(&mut self, use_inches: bool) -> String {
        self.measure.sync(&self.project);
        self.measure.use_inches = use_inches;
        self.measure_snapshot().to_string()
    }

    pub fn measure_pick(
        &mut self,
        key: VolumeKey,
        face: usize,
        point: Vec3,
        point_selection: bool,
    ) -> Result<String, SliceError> {
        self.measure.sync(&self.project);
        if !self.measure_allows(key) {
            return Ok(self.measure_snapshot().to_string());
        }
        let only_plane = self.measure.mode == MeasureMode::OnlyAssembly
            && self.measure.assembly_mode == AssemblyMode::FaceFace;
        let (feature, overlay) = {
            let cache = self.measure_cache(key)?;
            feature_at(cache, face, point, only_plane)?
        };
        let Some(feature) = feature else {
            return Ok(self.measure_snapshot().to_string());
        };
        let selection = if point_selection {
            select::item_point_on(feature, point, Some(key))
        } else {
            select::item_at(feature, Some(key), overlay, false)
        };
        if !assembly_rules::pick_allowed(self.measure.mode, self.measure.assembly_mode, &selection)
        {
            self.measure.wrong_feature = true;
            return Ok(self.measure_snapshot().to_string());
        }
        self.measure.reset_tip = false;
        self.measure.wrong_feature = false;
        self.measure.apply_item(selection);
        Ok(self.measure_snapshot().to_string())
    }

    pub fn measure_pick_center(&mut self, slot: usize) -> String {
        self.measure.sync(&self.project);
        if let Some(item) = self.measure.center_item(slot) {
            self.measure.reset_tip = false;
            self.measure.apply_item(item);
        }
        self.measure_snapshot().to_string()
    }

    pub fn measure_hover(
        &mut self,
        key: VolumeKey,
        face: usize,
        point: Vec3,
    ) -> Result<String, SliceError> {
        self.measure.sync(&self.project);
        if !self.measure_allows(key) {
            return Ok("null".to_owned());
        }
        let only_plane = self.measure.mode == MeasureMode::OnlyAssembly
            && self.measure.assembly_mode == AssemblyMode::FaceFace;
        let (feature, _) = {
            let cache = self.measure_cache(key)?;
            feature_at(cache, face, point, only_plane)?
        };
        let Some(feature) = feature else {
            return Ok("null".to_owned());
        };
        if !assembly_rules::hover_allowed(self.measure.mode, self.measure.assembly_mode, &feature) {
            return Ok("null".to_owned());
        }
        Ok(view::feature_value(&feature, &feature, &self.measure).to_string())
    }

    pub fn measure_reset(&mut self, which: usize) -> String {
        self.measure.sync(&self.project);
        self.measure.wrong_feature = false;
        match which {
            1 => {
                if self.measure.selected[1].is_some() {
                    self.measure.selected[0] = self.measure.selected[1].take();
                    self.measure.reset_tip = true;
                } else {
                    self.measure.selected[0] = None;
                    self.measure.reset_tip = false;
                }
            }
            2 => {
                self.measure.selected[1] = None;
                self.measure.reset_tip = false;
            }
            _ => self.measure.clear_features(),
        }
        self.measure_snapshot().to_string()
    }

    pub fn measure_escape(&mut self) -> String {
        self.measure.sync(&self.project);
        let handled = if self.measure.selected[1].is_some() {
            self.measure.selected[1] = None;
            true
        } else if self.measure.selected[0].is_some() {
            self.measure.selected[0] = None;
            true
        } else {
            false
        };
        self.measure.reset_tip = false;
        if handled {
            self.measure.wrong_feature = false;
        }
        json!({"handled": handled, "state": self.measure_snapshot()}).to_string()
    }
}

#[path = "measure/pick.rs"]
mod pick;
use pick::{build_cache, feature_at};
