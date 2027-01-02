use super::super::{Point3d, ProjectInstance, ProjectObject, ProjectVolume, Transform3d};
use super::part::{CutPart, cut_vertex, placed_min_z};
use crate::SliceError;
use crate::geometry::cut_mesh::{CutMesh, cut_mesh};
use crate::plater::{CutConnectors, CutOutput, CutPlacementChoice, CutPlane};

struct SingleCut<'a> {
    selected: &'a ProjectInstance,
    plane: &'a CutPlane,
    volume: &'a ProjectVolume,
    from_cut: Transform3d,
    instance_to_cut: Transform3d,
    offset: Point3d,
    ids: (u32, u32, u32),
}

impl SingleCut<'_> {
    fn materialize(&self, part: CutMesh, id: u32) -> CutPart {
        CutPart::new(part, self.from_cut, self.volume, id)
    }
}

impl ProjectObject {
    pub(super) fn cut_single_solid(
        &self,
        (selected, plane, volume): (&ProjectInstance, &CutPlane, &ProjectVolume),
        output: CutOutput<'_>,
        (object_id, volume_id, label): (u32, u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let instance_matrix = selected.transform();
        let offset = instance_matrix.transform_point(Point3d::new(0.0, 0.0, 0.0));
        let (from_cut, instance_to_cut) = plane.in_instance_frame(offset);
        let instance_linear = instance_matrix.without_translation();
        let to_cut = instance_to_cut.then(instance_linear).then(volume.transform);
        let mut triangles = volume.mesh.triangles().to_vec();
        if to_cut.linear_determinant() < 0.0 {
            for facet in &mut triangles {
                facet.swap(1, 2);
            }
        }
        let vertices = volume
            .mesh
            .vertices()
            .iter()
            .map(|&point| cut_vertex(to_cut, point))
            .collect();
        let parts = cut_mesh(vertices, &triangles, 0.0)?;
        let cut = SingleCut {
            selected,
            plane,
            volume,
            from_cut,
            instance_to_cut,
            offset,
            ids: (object_id, volume_id, label),
        };
        match output {
            CutOutput::Separate(placement) => self.cut_single_separate(cut, parts, placement),
            CutOutput::Connectors(connectors) => self.cut_single_connectors(cut, parts, connectors),
            CutOutput::Parts | CutOutput::Selection => {
                self.cut_single_parts(cut, parts, matches!(output, CutOutput::Parts))
            }
            CutOutput::Groove(_, _) => unreachable!(),
        }
    }

    fn cut_single_separate(
        &self,
        cut: SingleCut<'_>,
        parts: [CutMesh; 2],
        placement: [Option<CutPlacementChoice>; 2],
    ) -> Result<Vec<Self>, SliceError> {
        let halves = parts
            .into_iter()
            .zip(placement)
            .enumerate()
            .filter_map(|(side, (part, placement))| {
                let placement = placement?;
                if part.triangles.is_empty() {
                    return None;
                }
                Some((part, cut.plane.placement(side, placement)))
            })
            .enumerate()
            .map(|(index, (part, rotation))| {
                let index = index as u32;
                let part = cut.materialize(part, cut.ids.1 + index);
                let min_z = placed_min_z(&part.volume, rotation);
                self.cut_object(
                    cut.selected,
                    vec![part.volume],
                    (cut.ids.0 + index, cut.ids.2 + index),
                    (rotation, min_z),
                )
            })
            .collect::<Vec<_>>();
        if halves.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut would keep no result".into(),
            ));
        }
        Ok(halves)
    }

    fn cut_single_connectors(
        &self,
        cut: SingleCut<'_>,
        parts: [CutMesh; 2],
        connectors: CutConnectors<'_>,
    ) -> Result<Vec<Self>, SliceError> {
        let (count, name) = match connectors {
            CutConnectors::Horizontal(entries, name) => (entries.len() as u32, name),
            CutConnectors::Oriented(entries) | CutConnectors::OrientedPlaced(entries, _) => {
                (entries.len() as u32, "connector")
            }
        };
        if parts.iter().any(|part| part.triangles.is_empty()) {
            return Err(SliceError::InvalidInput(format!(
                "a {name} cut must split the solid into two nonempty halves"
            )));
        }
        let [upper, lower] = parts;
        let halves = [
            cut.materialize(upper, cut.ids.1),
            cut.materialize(lower, cut.ids.1 + 1 + count),
        ];
        let ids = (cut.ids.0, cut.ids.2);
        match connectors {
            CutConnectors::Horizontal(entries, _) => self.cut_with_connector_entries(
                cut.selected,
                halves,
                (entries, cut.offset, cut.from_cut),
                ids,
            ),
            CutConnectors::Oriented(entries) => self.cut_oriented_connectors(
                cut.selected,
                halves,
                (
                    entries,
                    cut.plane,
                    cut.offset,
                    cut.from_cut,
                    cut.instance_to_cut,
                ),
                (ids, crate::CutPlacement::default()),
            ),
            CutConnectors::OrientedPlaced(entries, placement) => self.cut_oriented_connectors(
                cut.selected,
                halves,
                (
                    entries,
                    cut.plane,
                    cut.offset,
                    cut.from_cut,
                    cut.instance_to_cut,
                ),
                (ids, placement),
            ),
        }
    }

    fn cut_single_parts(
        &self,
        cut: SingleCut<'_>,
        parts: [CutMesh; 2],
        split_parts: bool,
    ) -> Result<Vec<Self>, SliceError> {
        if split_parts && parts.iter().any(|part| part.triangles.is_empty()) {
            return Err(SliceError::InvalidInput(
                "a cut to parts must split the solid into two nonempty halves".into(),
            ));
        }
        let [upper, lower] = parts;
        let mut volumes = Vec::new();
        for (side, part, suffix, id) in [
            (0usize, upper, "_A", cut.ids.1),
            (1usize, lower, "_B", cut.ids.1 + 1),
        ]
        .into_iter()
        .filter(|(_, part, _, _)| !part.triangles.is_empty())
        {
            let mut cut_part = cut.materialize(part, id);
            cut_part.volume.name.push_str(suffix);
            volumes.push((side, cut_part.volume));
        }
        if volumes.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut would keep no result".into(),
            ));
        }
        let min_z = volumes
            .iter()
            .map(|(_, volume)| placed_min_z(volume, Transform3d::IDENTITY))
            .fold(f64::INFINITY, f64::min);
        Ok(vec![self.cut_object(
            cut.selected,
            volumes.into_iter().map(|(_, volume)| volume).collect(),
            (cut.ids.0, cut.ids.2),
            (Transform3d::IDENTITY, min_z),
        )])
    }
}
