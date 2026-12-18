//! Native slicedata payload model (`Print.cpp:5987-6915`).

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SliceDataPoint {
    pub x: i64,
    pub y: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SliceDataExPolygon {
    pub contour: Vec<SliceDataPoint>,
    pub holes: Vec<Vec<SliceDataPoint>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SliceDataBBox(pub [i64; 4]);

#[derive(Clone, Debug, PartialEq)]
pub struct SliceDataSurface {
    pub expolygon: SliceDataExPolygon,
    pub surface_type: u8,
    pub thickness: f64,
    pub thickness_layers: u16,
    pub bridge_angle: f64,
    pub extra_perimeters: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliceDataPath {
    pub polyline: Vec<[i64; 3]>,
    pub mm3_per_mm: f64,
    pub width: f32,
    pub height: f32,
    pub role: u8,
    pub no_extrusion: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SliceDataEntity {
    Path(Vec<SliceDataPath>),
    MultiPath(Vec<SliceDataPath>),
    Loop {
        loop_role: u8,
        paths: Vec<SliceDataPath>,
    },
    Collection {
        no_sort: bool,
        entities: Vec<SliceDataEntity>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliceDataPolyline {
    pub points: Vec<SliceDataPoint>,
    pub arc_fitting: Vec<SliceDataArc>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliceDataArc {
    pub start: SliceDataPoint,
    pub end: SliceDataPoint,
    pub center: [f64; 2],
    pub radius: f64,
    pub clockwise: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliceDataLayerRegion {
    pub config_hash: u64,
    pub slices: Vec<SliceDataSurface>,
    pub raw_slices: Vec<SliceDataExPolygon>,
    pub thin_fills: SliceDataEntity,
    pub fill_expolygons: Vec<SliceDataExPolygon>,
    pub fill_surfaces: Vec<SliceDataSurface>,
    pub fill_no_overlap_expolygons: Vec<SliceDataExPolygon>,
    pub unsupported_bridge_edges: Vec<SliceDataPolyline>,
    pub perimeters: SliceDataEntity,
    pub fills: SliceDataEntity,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliceDataLayer {
    pub print_z: f64,
    pub height: f64,
    pub slice_z: f64,
    pub layer_id: usize,
    pub sliced_polygons: Vec<SliceDataExPolygon>,
    pub sliced_bboxes: Vec<SliceDataBBox>,
    pub overhang_polygons: Vec<SliceDataExPolygon>,
    pub overhang_bbox: SliceDataBBox,
    pub layer_regions: Vec<SliceDataLayerRegion>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliceDataSupportLayer {
    pub layer: SliceDataLayer,
    pub interface_id: usize,
    pub support_type: i64,
    pub support_islands: Vec<SliceDataExPolygon>,
    pub support_fills: SliceDataEntity,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliceDataFirstLayerGroup {
    pub group_id: u64,
    pub volume_ids: Vec<usize>,
    pub slices: Vec<SliceDataExPolygon>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliceDataObject {
    pub name: String,
    pub identify_id: u64,
    pub layers: Vec<SliceDataLayer>,
    pub support_layers: Vec<SliceDataSupportLayer>,
    pub first_layer_groups: Vec<SliceDataFirstLayerGroup>,
}
