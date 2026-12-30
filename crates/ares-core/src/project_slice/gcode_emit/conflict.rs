//! `ConflictChecker.cpp/.hpp`: `Print::process` conflict detection.
mod collect;
mod intersect;

use super::layers::Schedule;
use crate::{
    SliceError, SlicerContext,
    gcode_processor::PathConflict,
    geometry::{Line, Point},
    project_slice::{
        island_print_order::OrderedExtrusionLayer,
        perimeters::classic::traversal::PreparedPostClassicTraversal,
        support_material::InstalledSupportLayer,
    },
    slicer_context::PathConflictMode,
};

pub(super) struct Layer {
    bottom: f32,
    bounds: Option<[i64; 4]>,
    lines: Vec<(Line, bool)>,
}
impl Layer {
    pub(super) fn new(bottom: f32) -> Self {
        Self {
            bottom,
            bounds: None,
            lines: Vec::new(),
        }
    }
    pub(super) fn path(&mut self, points: impl Iterator<Item = Point>, support: bool) {
        let mut previous: Option<Point> = None;
        for point in points {
            if let Some(start) = previous {
                let seg_box = [
                    start.x().min(point.x()),
                    start.y().min(point.y()),
                    start.x().max(point.x()),
                    start.y().max(point.y()),
                ];
                self.bounds = union_box(self.bounds, seg_box);
                self.lines.push((Line::new(start, point), support));
            }
            previous = Some(point);
        }
    }
}

struct Bucket {
    source: usize,
    owner: usize,
    shift: Point,
    index: usize,
    bottom: f32,
    queued: bool,
}
impl Bucket {
    fn new(source: usize, owner: usize, shift: Point) -> Self {
        Self {
            source,
            owner,
            shift,
            index: 0,
            bottom: 0.0,
            queued: true,
        }
    }
    fn raise(&mut self, layers: &[Layer]) {
        let previous = self.bottom;
        if let Some(layer) = layers.get(self.index) {
            let bottom = layer.bottom;
            while self.index < layers.len() && layers[self.index].bottom == bottom {
                self.index += 1;
            }
            self.bottom = layers
                .get(self.index)
                .unwrap_or_else(|| layers.last().unwrap())
                .bottom;
        }
        self.queued = self.bottom != previous && self.index < layers.len();
    }
}

pub(super) fn check_print(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    schedule: &Schedule,
    context: &SlicerContext<'_>,
) -> Result<Option<PathConflict>, SliceError> {
    if context.no_check {
        return Ok(None);
    }
    let mode = context.path_conflict_mode;
    let Some((names, bottom_z_mm, owners)) = check(
        traversal,
        objects,
        support,
        schedule,
        !matches!(mode, PathConflictMode::TowerOnly),
    ) else {
        return Ok(None);
    };
    let object_names = names.map(str::to_owned);
    let object_ids = owners.map(|(object_id, _)| object_id);
    let instance_ids = owners.map(|(_, instance_id)| instance_id);
    match mode {
        PathConflictMode::Gui if schedule.tower.is_none() => Ok(Some(PathConflict {
            object_names,
            bottom_z_mm,
            layer: 0,
            object_ids,
            instance_ids,
        })),
        PathConflictMode::Cli => Err(SliceError::GcodePathConflict(object_names)),
        _ => Err(SliceError::InvalidInput(
            SliceError::GcodePathConflict(object_names).to_string(),
        )),
    }
}

type OwnerIdentity = (Option<u32>, Option<u32>);

fn check<'a>(
    traversal: &'a PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    schedule: &Schedule,
    check_without_tower: bool,
) -> Option<([&'a str; 2], f32, [OwnerIdentity; 2])> {
    let mut sources = Vec::new();
    let mut buckets = Vec::new();
    let mut names = Vec::new();
    let mut owners: Vec<OwnerIdentity> = Vec::new();
    if let Some(tower) = &schedule.tower {
        sources.push(tower.fake_layers(
            &traversal.resolved.views.full,
            traversal.scale,
            super::wipe_tower::plate_position(traversal),
        ));
        buckets.push(Bucket::new(0, 0, Point::new(0, 0)));
        names.push("WipeTower");
        owners.push((None, None));
    } else if !check_without_tower || schedule.instances.iter().map(Vec::len).sum::<usize>() <= 1 {
        // ConflictChecker.cpp:241–246: no pair can conflict with fewer than two owners.
        return None;
    }
    for (index, copies) in schedule.instances.iter().enumerate() {
        let source = sources.len();
        sources.push(collect::object(&objects[index], &traversal.objects[index]));
        sources.push(collect::support(&support[index]));
        let source_index = traversal.objects[index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object
            .identity()
            .0;
        let object = &traversal.project.objects()[source_index];
        for copy in copies {
            let owner = names.len();
            names.push(object.name());
            let instance_id = object
                .instances()
                .get(copy.source_instance)
                .map(|instance| instance.instance_id());
            owners.push((Some(object.id()), instance_id));
            buckets.push(Bucket::new(source, owner, copy.shift));
            buckets.push(Bucket::new(source + 1, owner, copy.shift));
        }
    }
    let cell_size = (1.0 / traversal.scale.factor()) as i64;
    let mut step = OverlapScratch {
        cell_size,
        scale: traversal.scale,
        has_tower: schedule.tower.is_some(),
        owner_boxes: vec![None; names.len()],
        other_boxes: vec![None; names.len()],
        lines: Vec::new(),
        grid: intersect::GridScratch::default(),
    };
    loop {
        step.owner_boxes.fill(None);
        let mut minimum = f32::MAX;
        for bucket in &buckets {
            if bucket.queued {
                minimum = minimum.min(bucket.bottom);
            }
            if let Some(cbox) = bucket_cell_bounds(bucket, &sources[bucket.source], cell_size) {
                step.owner_boxes[bucket.owner] = union_box(step.owner_boxes[bucket.owner], cbox);
            }
        }
        if minimum == f32::MAX {
            break;
        }
        let any_overlap = compute_other_boxes(&step.owner_boxes, &mut step.other_boxes);
        if any_overlap && let Some(hit) = step.check_step(&buckets, &sources) {
            return Some((
                [names[hit.0], names[hit.1]],
                minimum,
                [owners[hit.0], owners[hit.1]],
            ));
        }
        for bucket in &mut buckets {
            if bucket.queued && f64::from((bucket.bottom - minimum).abs()) < 1e-4 {
                bucket.raise(&sources[bucket.source]);
            }
        }
    }
    None
}

type CellBox = [i64; 4];

struct OverlapScratch {
    cell_size: i64,
    scale: crate::geometry::CoordinateScale,
    has_tower: bool,
    owner_boxes: Vec<Option<CellBox>>,
    other_boxes: Vec<Option<CellBox>>,
    lines: Vec<intersect::OwnedLine>,
    grid: intersect::GridScratch,
}

impl OverlapScratch {
    fn check_step(&mut self, buckets: &[Bucket], sources: &[Vec<Layer>]) -> Option<(usize, usize)> {
        self.lines.clear();
        for bucket in buckets {
            if let Some(filter_box) = self.other_boxes[bucket.owner] {
                append_current(
                    &mut self.lines,
                    bucket,
                    &sources[bucket.source],
                    filter_box,
                    self.cell_size,
                );
            }
        }
        let (mut first, mut second) = intersect::find(&self.lines, self.scale, &mut self.grid)?;
        if self.has_tower && second == 0 {
            std::mem::swap(&mut first, &mut second);
        }
        Some((first, second))
    }
}

fn compute_other_boxes(
    owner_boxes: &[Option<CellBox>],
    other_boxes: &mut [Option<CellBox>],
) -> bool {
    other_boxes.fill(None);
    let mut any_overlap = false;
    for (owner, owner_box) in owner_boxes.iter().enumerate() {
        let Some(my_box) = *owner_box else {
            continue;
        };
        other_boxes[owner] = union_overlapping_others(owner_boxes, owner, my_box);
        any_overlap |= other_boxes[owner].is_some();
    }
    any_overlap
}

fn union_overlapping_others(
    owner_boxes: &[Option<CellBox>],
    owner: usize,
    my_box: CellBox,
) -> Option<CellBox> {
    let mut acc = None;
    for (other, other_box) in owner_boxes.iter().enumerate() {
        if other != owner
            && let Some(obox) = *other_box
            && boxes_overlap(my_box, obox)
        {
            acc = union_box(acc, obox);
        }
    }
    acc
}

#[inline]
fn union_box(acc: Option<[i64; 4]>, b: [i64; 4]) -> Option<[i64; 4]> {
    Some(match acc {
        Some(a) => [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ],
        None => b,
    })
}

#[inline]
fn boxes_overlap(a: [i64; 4], b: [i64; 4]) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}

#[inline]
fn to_cell_box(bounds: [i64; 4], shift: Point, cell: i64) -> [i64; 4] {
    [
        (bounds[0] + shift.x()) / cell,
        (bounds[1] + shift.y()) / cell,
        (bounds[2] + shift.x()) / cell,
        (bounds[3] + shift.y()) / cell,
    ]
}

fn bucket_cell_bounds(bucket: &Bucket, layers: &[Layer], cell: i64) -> Option<[i64; 4]> {
    let current = layers.get(bucket.index)?;
    let mut result = None;
    for layer in layers[bucket.index..]
        .iter()
        .take_while(|layer| layer.bottom == current.bottom)
    {
        if let Some(bounds) = layer.bounds {
            result = union_box(result, to_cell_box(bounds, bucket.shift, cell));
        }
    }
    result
}

fn append_current(
    output: &mut Vec<intersect::OwnedLine>,
    bucket: &Bucket,
    layers: &[Layer],
    filter_box: [i64; 4],
    cell: i64,
) {
    let Some(current) = layers.get(bucket.index) else {
        return;
    };
    let (sx, sy) = (bucket.shift.x(), bucket.shift.y());
    for layer in layers[bucket.index..]
        .iter()
        .take_while(|layer| layer.bottom == current.bottom)
    {
        let Some(bounds) = layer.bounds else {
            continue;
        };
        if !boxes_overlap(to_cell_box(bounds, bucket.shift, cell), filter_box) {
            continue;
        }
        for &(line, support) in &layer.lines {
            let shifted = Line::new(
                Point::new(line.a.x() + sx, line.a.y() + sy),
                Point::new(line.b.x() + sx, line.b.y() + sy),
            );
            let owned = intersect::OwnedLine::new(shifted, bucket.owner, support);
            let seg_cbox = [
                owned.min_x / cell,
                owned.min_y / cell,
                owned.max_x / cell,
                owned.max_y / cell,
            ];
            if boxes_overlap(seg_cbox, filter_box) {
                output.push(owned);
            }
        }
    }
}
