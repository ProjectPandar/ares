mod agg_raster;
pub(crate) mod arc_welder;
mod bbox_clip;
mod bounding_box;
mod bridge_direction;
mod chain_points;
mod clipper;
mod clipper2;
mod convex_hull;
mod quickhull;
pub(crate) mod ray_triangle;
pub use quickhull::{ConvexHull3d, convex_hull_3d};
mod coord;
pub(crate) mod cut_mesh;
mod edge_grid;
pub(crate) mod enclosing_circle;
mod expolygon;
mod line;
pub(crate) mod line_distance_tree;
mod line_split;
pub(crate) mod marching_squares;
pub(crate) mod medial_axis;
pub(crate) mod mesh_normals;
pub(crate) mod mutable_polygon;
pub(crate) mod point_hash_map;
mod point_ordering;
mod polygon;
mod polyline;
mod region_expansion;
mod rotation_scaling;
pub(crate) mod simplification;
pub(crate) mod support_grid;
pub(crate) mod voronoi;

pub(crate) use bbox_clip::{
    clip_clipper_expolygons_with_subject_bbox, clip_clipper_expolygons_with_subject_bbox_mode,
    clip_clipper_polygons_with_subject_bbox,
};
pub use bounding_box::BoundingBox;
pub(crate) use bounding_box::{chain_expolygons, chain_expolygons_order};
pub(crate) use bridge_direction::detect_bridging_direction;
pub(crate) use chain_points::{chain_points, chain_points_with_start, chain_segments_exact};
pub(crate) use clipper::ClipOperation;
pub(crate) use clipper::offset_lines;
pub(crate) use clipper::ordering::{
    GccHashKey, GccHashMap, GccIntHashMap, fixed_gcc_sort_by, fixed_msvc_sort_by, stable_sort_by,
};
pub(crate) use clipper::raw_offset_paths;
pub(crate) use clipper::union_contours;
pub(crate) use clipper::z_clip::{
    ZTaggedPath, clip_open_path_widths, shrink_expolygon_with_contour_idx,
};
pub(crate) use clipper::{
    ClipperError, FillRule, JoinType, SAFETY_OFFSET, closing_ex, diff_pl, difference_ex,
    difference_ex_at, difference_ex_polygons, difference_ex_polygons_with_safety_offset,
    difference_ex_refs, difference_ex_with_safety_offset, difference_open_polylines,
    difference_polygons_ex, difference_polygons_ex_with_safety_offset, difference_polygons_paths,
    difference_polygons_paths_with_safety_offset, intersection_ex, intersection_ex_at,
    intersection_ex_polygons, intersection_ex_refs, intersection_ex_refs_ex,
    intersection_ex_with_safety_offset, intersection_open_polylines, intersection_pl,
    intersection_polygons_ex, intersection_polygons_ex_with_safety_offset,
    intersection_polygons_paths, intersection_polygons_paths_with_safety_offset,
    intersection_polygons_polygons_ex, offset_expolygon, offset_expolygon_refs_paths,
    offset_expolygons, offset_expolygons_paths, offset_open_paths, offset_paths, offset_paths_tree,
    offset2_ex, open_polyline_inside_expolygon, opening_ex, opening_ex_at, opening_paths,
    point_in_polygon, union_even_odd_polygons_paths, union_ex, union_ex_at, union_expolygons,
    union_expolygons_at, union_polygons_paths, union_polygons_paths_pair, union_safety_offset_ex,
    union_safety_offset_expolygons, union_safety_offset_polygons, variable_offset_inner_ex, xor_ex,
};
pub(crate) use clipper2::EndType;
pub(crate) use convex_hull::convex_hull;
pub use coord::Point;
pub(crate) use coord::{Coord, CoordinateScale};

pub(crate) fn triangulate_expolygon_3d(
    expolygon: &ExPolygon,
    z: f64,
    flip: bool,
    scale: CoordinateScale,
) -> Vec<[f64; 3]> {
    let contours: Vec<_> = std::iter::once(expolygon.contour())
        .chain(expolygon.holes())
        .map(|polygon| {
            polygon
                .points()
                .iter()
                .map(|point| [scale.unscale(point.x()), scale.unscale(point.y()), 0.0])
                .collect()
        })
        .collect();
    ares_cad::tessellation::tessellate(&contours, z, flip)
}
pub(crate) use edge_grid::{ClosestPointResult, EdgeGrid, GridEdge};
pub use expolygon::ExPolygon;
pub(crate) use expolygon::keep_largest_contour_only;
pub(crate) use line::{Line, ThickLine, liang_barsky_interval};
pub(crate) use line_distance_tree::{FloatLineDistanceTree, LineDistanceTree};
pub(crate) use line_split::{SplitJunction, split_line};
pub(crate) use medial_axis::medial_axis;
pub(crate) use point_ordering::{
    chain_instances_best_of, chain_instances_snake, chain_points_with_postprocessing,
    order_points_with_strategy,
};
pub use polygon::Polygon;
pub(crate) use polyline::{Polyline, ThickPolyline, points_length, to_thick_polylines};
pub(crate) use region_expansion::{
    RegionExpansion, RegionExpansionEx, RegionExpansionParameters, WaveSeed, expand_expolygons,
    expand_merge_expolygons, merge_expansions_into_expolygons, propagate_waves, propagate_waves_ex,
    propagate_waves_ex_from_sources_with_steps, propagate_waves_from_sources,
    propagate_waves_from_sources_with_steps, wave_seeds,
};
pub(crate) use rotation_scaling::{
    Matrix3, compute_rotation_scaling, jacobi_svd, multiply_transpose,
};
pub(crate) use simplification::{
    append_simplified_expolygon, simplify_closed_points, simplify_expolygon_polygons,
};

type DetectBridgingDirection = fn(&[Line], &[Polygon], CoordinateScale) -> ((f64, f64), f64);
type BinaryExOperation = fn(&[ExPolygon], &[ExPolygon]) -> Result<Vec<ExPolygon>, ClipperError>;
type PolygonClipOperation = fn(&[ExPolygon], &[Polygon]) -> Result<Vec<ExPolygon>, ClipperError>;
type PolygonBinaryExOperation = fn(&[Polygon], &[Polygon]) -> Result<Vec<ExPolygon>, ClipperError>;
type MixedPolygonExOperation = fn(&[Polygon], &[ExPolygon]) -> Result<Vec<ExPolygon>, ClipperError>;
type ExPolygonsOffsetOperation =
    fn(&[ExPolygon], f32, JoinType, f64) -> Result<Vec<ExPolygon>, ClipperError>;
type VariableOffsetOperation =
    fn(&ExPolygon, &[Vec<f32>], f64) -> Result<Vec<ExPolygon>, ClipperError>;
type WaveSeedsFn = fn(
    &[ExPolygon],
    &[ExPolygon],
    f32,
    bool,
    CoordinateScale,
) -> Result<Vec<WaveSeed>, ClipperError>;
type RegionExpansionOperation = fn(
    &[WaveSeed],
    &[ExPolygon],
    &RegionExpansionParameters,
) -> Result<Vec<RegionExpansion>, ClipperError>;
type RegionExpansionExOperation = fn(
    &[WaveSeed],
    &[ExPolygon],
    &RegionExpansionParameters,
) -> Result<Vec<RegionExpansionEx>, ClipperError>;
type RegionExpansionExFromSourcesWithStepsOperation =
    fn(
        &[ExPolygon],
        &[ExPolygon],
        f32,
        f32,
        usize,
        CoordinateScale,
    ) -> Result<Vec<RegionExpansionEx>, ClipperError>;
type RegionExpansionFromSourcesOperation = fn(
    &[ExPolygon],
    &[ExPolygon],
    &RegionExpansionParameters,
    CoordinateScale,
) -> Result<Vec<RegionExpansion>, ClipperError>;
type RegionExpansionFromSourcesWithStepsOperation =
    fn(
        &[ExPolygon],
        &[ExPolygon],
        f32,
        f32,
        usize,
        CoordinateScale,
    ) -> Result<Vec<RegionExpansion>, ClipperError>;
type ExpandExPolygonsOperation = fn(
    &[ExPolygon],
    &[ExPolygon],
    f32,
    f32,
    usize,
    CoordinateScale,
) -> Result<Vec<Vec<Polygon>>, ClipperError>;
type ExpandMergeOperation = fn(
    Vec<ExPolygon>,
    &[ExPolygon],
    &RegionExpansionParameters,
    CoordinateScale,
) -> Result<Vec<ExPolygon>, ClipperError>;
type MergeExpansionsOperation = fn(
    Vec<ExPolygon>,
    Vec<RegionExpansion>,
    CoordinateScale,
) -> Result<Vec<ExPolygon>, ClipperError>;
type EdgeGridVisitor = fn(usize, usize, &[GridEdge]) -> bool;
type EdgeGridClosestPointQuery =
    fn(&EdgeGrid, Point, Coord) -> Result<Option<ClosestPointResult>, ClipperError>;

const _: DetectBridgingDirection = detect_bridging_direction;
const _: usize = std::mem::size_of::<Coord>();
const _: fn(&Polygon) -> Option<BoundingBox> = BoundingBox::from_polygon;
const _: fn(&ExPolygon) -> Option<BoundingBox> = BoundingBox::from_expolygon;
const _: fn(BoundingBox) -> Point = BoundingBox::center;
const _: fn(&[ExPolygon]) -> Option<BoundingBox> = BoundingBox::from_expolygons;
const _: fn(&[Polygon]) -> Option<BoundingBox> = BoundingBox::from_polygons;
const _: fn(&mut BoundingBox, Coord) = BoundingBox::offset;
const _: fn(&[ExPolygon]) -> Vec<usize> = chain_expolygons_order;
const _: fn(Vec<ExPolygon>) -> Vec<ExPolygon> = chain_expolygons;
const _: fn(&[Polygon], BoundingBox) -> Vec<Polygon> = clip_clipper_polygons_with_subject_bbox;
const _: fn(&[ExPolygon], BoundingBox) -> Vec<Polygon> = clip_clipper_expolygons_with_subject_bbox;
const _: fn(CoordinateScale) -> f64 = CoordinateScale::factor;
const _: fn(CoordinateScale, f64) -> Option<Coord> = CoordinateScale::checked_scale;
const _: fn(CoordinateScale, Coord) -> f64 = CoordinateScale::unscale;
const _: fn(Coord, Coord) -> Point = Point::new;
const _: fn(Point) -> Coord = Point::x;
const _: fn(Point) -> Coord = Point::y;
const _: fn(Polygon) -> Vec<Point> = Polygon::into_points;
const _: fn(&Polygon) -> Polyline = Polygon::split_at_first_point;
const _: fn(&Polyline) -> bool = Polyline::is_valid;
const _: fn(Point, Point) -> ThickLine = ThickLine::new;
const _: fn(Point, Point, f64, f64) -> ThickLine = ThickLine::with_widths;
const _: fn(&mut ThickPolyline) = ThickPolyline::reverse;
const _: fn(&mut ThickPolyline) = ThickPolyline::clear;
const _: fn(&ThickPolyline) -> Vec<ThickLine> = ThickPolyline::thicklines;
const _: fn(&mut ThickPolyline, usize) = ThickPolyline::start_at_index;
const _: fn(Vec<Polyline>, f64) -> Vec<ThickPolyline> = to_thick_polylines;
type PolygonPolylineClip = fn(&[Polygon], &[Polygon]) -> Result<Vec<Polyline>, ClipperError>;
type OpenPolylineClip = fn(&[Polyline], &[Polygon]) -> Result<Vec<Polyline>, ClipperError>;
const _: PolygonPolylineClip = intersection_pl;
const _: PolygonPolylineClip = diff_pl;
const _: OpenPolylineClip = difference_open_polylines;
const _: OpenPolylineClip = intersection_open_polylines;
const _: fn(&Polygon) -> f64 = Polygon::area;
const _: fn(Polygon, Vec<Polygon>) -> ExPolygon = ExPolygon::new;
const _: fn(&ExPolygon) -> &Polygon = ExPolygon::contour;
const _: fn(&ExPolygon) -> &[Polygon] = ExPolygon::holes;
const _: fn(ExPolygon) -> (Polygon, Vec<Polygon>) = ExPolygon::into_parts;
const _: fn(&mut Vec<ExPolygon>) = keep_largest_contour_only;
const _: BinaryExOperation = difference_ex;
const _: BinaryExOperation = difference_ex_with_safety_offset;
const _: PolygonClipOperation = difference_ex_polygons;
const _: PolygonClipOperation = difference_ex_polygons_with_safety_offset;
const _: PolygonBinaryExOperation = difference_polygons_ex;
const _: PolygonBinaryExOperation = difference_polygons_ex_with_safety_offset;
const _: BinaryExOperation = intersection_ex;
const _: MixedPolygonExOperation = intersection_polygons_ex;
const _: PolygonBinaryExOperation = intersection_polygons_polygons_ex;
const _: BinaryExOperation = union_expolygons;
const _: BinaryExOperation = xor_ex;
const _: ExPolygonsOffsetOperation = offset_expolygons;
const _: ExPolygonsOffsetOperation = closing_ex;
const _: VariableOffsetOperation = variable_offset_inner_ex;
const _: WaveSeedsFn = wave_seeds;
const _: RegionExpansionOperation = propagate_waves;
const _: RegionExpansionExOperation = propagate_waves_ex;
const _: RegionExpansionExFromSourcesWithStepsOperation =
    propagate_waves_ex_from_sources_with_steps;
const _: RegionExpansionFromSourcesOperation = propagate_waves_from_sources;
const _: RegionExpansionFromSourcesWithStepsOperation = propagate_waves_from_sources_with_steps;
const _: ExpandExPolygonsOperation = expand_expolygons;
const _: MergeExpansionsOperation = merge_expansions_into_expolygons;
const _: ExpandMergeOperation = expand_merge_expolygons;
const _: fn(f32, f32, usize, CoordinateScale) -> RegionExpansionParameters =
    RegionExpansionParameters::build;
const _: fn(ExPolygon, f64, &mut Vec<ExPolygon>) -> Result<(), ClipperError> =
    append_simplified_expolygon;
const _: fn(&ExPolygon, f64) -> Result<Vec<Polygon>, ClipperError> = simplify_expolygon_polygons;
const _: fn(Point, Point, Point) -> f64 = simplification::distance_to_segment_squared;
const _: fn(&[Point], f64) -> Vec<Point> = simplification::douglas_peucker;
const _: fn(Vec<Point>, f64) -> Vec<Point> = simplification::simplify_closed_points;
const _: fn(&ExPolygon, Point, Point, Coord) -> Result<EdgeGrid, ClipperError> = EdgeGrid::new;
const _: fn(&EdgeGrid) -> (Point, Point) = EdgeGrid::bounds;
const _: fn(&EdgeGrid) -> Coord = EdgeGrid::resolution;
const _: fn(&EdgeGrid) -> (usize, usize) = EdgeGrid::dimensions;
const _: fn(&EdgeGrid, usize) -> &[Point] = EdgeGrid::contour;
const _: fn(&EdgeGrid, GridEdge) -> (Point, Point) = EdgeGrid::segment;
const _: fn(&EdgeGrid, Point, Point, EdgeGridVisitor) =
    EdgeGrid::visit_cells_intersecting_box::<EdgeGridVisitor>;
const _: EdgeGridClosestPointQuery = EdgeGrid::closest_point_signed_distance;
const _: fn(&EdgeGrid, Point, Point, EdgeGridVisitor) -> Result<(), ClipperError> =
    EdgeGrid::visit_cells_intersecting_line::<EdgeGridVisitor>;
