use ares_core::measure::{
    AngleAndEdges, AssemblyAction, DistAndPoints, MeasurementResult, Measuring, SurfaceFeature,
    SurfaceFeatureType, Vec3, can_set_xyz_distance, get_assembly_action, get_measurement,
};
use ares_core::{Point3d, Transform3d};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

fn parse_bits(s: &str, digits: usize) -> u64 {
    let t = s.strip_prefix("0x").unwrap_or(s);
    assert!(t.len() <= digits, "bits string too long: {s}");
    u64::from_str_radix(t, 16).unwrap()
}
fn parse_u32(s: &str) -> u32 {
    parse_bits(s, 8) as u32
}
fn parse_u64(s: &str) -> u64 {
    parse_bits(s, 16)
}
fn parse_double(v: &Value) -> f64 {
    if let Some(s) = v.as_str() {
        f64::from_bits(parse_u64(s))
    } else {
        v.as_f64().unwrap()
    }
}
fn double_hex(v: f64) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".into() } else { "-inf".into() };
    }
    format!("0x{:016x}", v.to_bits())
}
fn float_hex(v: f32) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".into() } else { "-inf".into() };
    }
    format!("0x{:08x}", v.to_bits())
}
fn vec3_from_json(v: &Value) -> Vec3 {
    let a = v.as_array().expect("vec3");
    Vec3([
        parse_double(&a[0]),
        parse_double(&a[1]),
        parse_double(&a[2]),
    ])
}
fn vec3_json(v: Vec3) -> Value {
    Value::Array(vec![
        double_hex(v.0[0]).into(),
        double_hex(v.0[1]).into(),
        double_hex(v.0[2]).into(),
    ])
}
fn transform_from_json(v: &Value) -> Transform3d {
    let a = v.as_array().expect("matrix");
    let mut m = [[0.0_f64; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            m[r][c] = parse_double(&a[r * 4 + c]);
        }
    }
    let values = [
        m[0][0], m[1][0], m[2][0], m[0][1], m[1][1], m[2][1], m[0][2], m[1][2], m[2][2], m[0][3],
        m[1][3], m[2][3],
    ];
    let text = values.map(|v| format!("{v:?}")).join(" ");
    Transform3d::parse_3mf(&text).unwrap()
}

fn feature_json(f: &SurfaceFeature) -> Value {
    let mut out = Map::new();
    out.insert("t".into(), Value::from(f.get_type() as i32));
    match f.get_type() {
        SurfaceFeatureType::Point => {
            out.insert("p1".into(), vec3_json(f.get_point()));
            out.insert("p2".into(), vec3_json(Vec3::ZERO));
            out.insert("p3".into(), Value::Null);
            out.insert("v".into(), Value::from(double_hex(f.get_value())));
        }
        SurfaceFeatureType::Edge => {
            let (a, b) = f.get_edge();
            out.insert("p1".into(), vec3_json(a));
            out.insert("p2".into(), vec3_json(b));
            out.insert(
                "p3".into(),
                f.get_extra_point().map_or(Value::Null, vec3_json),
            );
            out.insert("v".into(), Value::from(double_hex(f.get_value())));
        }
        SurfaceFeatureType::Circle => {
            let (c, r, n) = f.get_circle();
            out.insert("p1".into(), vec3_json(c));
            out.insert("p2".into(), vec3_json(n));
            out.insert("p3".into(), Value::Null);
            out.insert("v".into(), Value::from(double_hex(r)));
        }
        SurfaceFeatureType::Plane => {
            let (_i, n, o) = f.get_plane();
            out.insert("p1".into(), vec3_json(n));
            out.insert("p2".into(), vec3_json(o));
            out.insert("p3".into(), Value::Null);
            out.insert("v".into(), Value::from(double_hex(f.get_value())));
        }
        SurfaceFeatureType::Undef => {
            out.insert("p1".into(), vec3_json(Vec3::ZERO));
            out.insert("p2".into(), vec3_json(Vec3::ZERO));
            out.insert("p3".into(), Value::Null);
            out.insert("v".into(), Value::from(double_hex(f.get_value())));
        }
    }
    Value::Object(out)
}

fn dist_json(d: Option<DistAndPoints>) -> Value {
    match d {
        None => Value::Null,
        Some(d) => {
            let mut o = Map::new();
            o.insert("dist".into(), Value::from(double_hex(d.dist)));
            o.insert("from".into(), vec3_json(d.from));
            o.insert("to".into(), vec3_json(d.to));
            Value::Object(o)
        }
    }
}
fn angle_json(a: Option<AngleAndEdges>) -> Value {
    match a {
        None => Value::Null,
        Some(a) => {
            let mut o = Map::new();
            o.insert("angle".into(), Value::from(double_hex(a.angle)));
            o.insert("center".into(), vec3_json(a.center));
            o.insert(
                "e1".into(),
                Value::Array(vec![vec3_json(a.e1.0), vec3_json(a.e1.1)]),
            );
            o.insert(
                "e2".into(),
                Value::Array(vec![vec3_json(a.e2.0), vec3_json(a.e2.1)]),
            );
            o.insert("radius".into(), Value::from(double_hex(a.radius)));
            o.insert("coplanar".into(), Value::Bool(a.coplanar));
            Value::Object(o)
        }
    }
}
fn measure_json(m: &MeasurementResult) -> Value {
    let mut o = Map::new();
    o.insert("angle".into(), angle_json(m.angle));
    o.insert("distance_infinite".into(), dist_json(m.distance_infinite));
    o.insert("distance_strict".into(), dist_json(m.distance_strict));
    o.insert(
        "distance_xyz".into(),
        m.distance_xyz.map_or(Value::Null, vec3_json),
    );
    Value::Object(o)
}
fn assembly_json(a: &AssemblyAction) -> Value {
    let mut o = Map::new();
    o.insert(
        "can_set_to_parallel".into(),
        Value::Bool(a.can_set_to_parallel),
    );
    o.insert(
        "can_set_to_center_coincidence".into(),
        Value::Bool(a.can_set_to_center_coincidence),
    );
    o.insert(
        "can_set_feature_1_reverse_rotation".into(),
        Value::Bool(a.can_set_feature_1_reverse_rotation),
    );
    o.insert(
        "can_set_feature_2_reverse_rotation".into(),
        Value::Bool(a.can_set_feature_2_reverse_rotation),
    );
    o.insert(
        "can_around_center_of_faces".into(),
        Value::Bool(a.can_around_center_of_faces),
    );
    o.insert(
        "has_parallel_distance".into(),
        Value::Bool(a.has_parallel_distance),
    );
    o.insert(
        "parallel_distance".into(),
        Value::from(float_hex(a.parallel_distance)),
    );
    o.insert(
        "angle_radian".into(),
        Value::from(float_hex(a.angle_radian)),
    );
    Value::Object(o)
}

fn pair_selected(selection: &Value, a: SurfaceFeatureType, b: SurfaceFeatureType) -> bool {
    if let Some(s) = selection.as_str() {
        return s == "all";
    }
    let lo = (a as i32).min(b as i32);
    let hi = (a as i32).max(b as i32);
    selection.as_array().unwrap().iter().any(|entry| {
        let arr = entry.as_array().unwrap();
        let x = arr[0].as_i64().unwrap() as i32;
        let y = arr[1].as_i64().unwrap() as i32;
        x.min(y) == lo && x.max(y) == hi
    })
}

pub fn run_fixture(spec: &Value) -> Value {
    let vertices: Vec<Point3d> = spec["vertices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let a = v.as_array().unwrap();
            Point3d::new(
                f32::from_bits(parse_u32(a[0].as_str().unwrap())) as f64,
                f32::from_bits(parse_u32(a[1].as_str().unwrap())) as f64,
                f32::from_bits(parse_u32(a[2].as_str().unwrap())) as f64,
            )
        })
        .collect();
    let triangles: Vec<[u32; 3]> = spec["indices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let a = t.as_array().unwrap();
            [
                a[0].as_u64().unwrap() as u32,
                a[1].as_u64().unwrap() as u32,
                a[2].as_u64().unwrap() as u32,
            ]
        })
        .collect();
    let mut transforms: BTreeMap<String, Transform3d> = BTreeMap::new();
    transforms.insert("identity".into(), Transform3d::IDENTITY);
    if let Some(obj) = spec.get("transforms").and_then(Value::as_object) {
        for (name, m) in obj {
            transforms.insert(name.clone(), transform_from_json(m));
        }
    }
    let mut measuring = Measuring::new(&vertices, &triangles);
    let num_planes = measuring.get_num_of_planes();
    let mut local_features: Vec<Vec<SurfaceFeature>> = Vec::new();
    let mut planes_json = Vec::new();
    for p in 0..num_planes as usize {
        let facets: Vec<Value> = measuring
            .get_plane_triangle_indices(p)
            .iter()
            .map(|&f| Value::from(f))
            .collect();
        let features = measuring.get_plane_features(p).to_vec();
        let fj: Vec<Value> = features.iter().map(feature_json).collect();
        local_features.push(features);
        let mut po = Map::new();
        po.insert("facets".into(), Value::Array(facets));
        po.insert("features".into(), Value::Array(fj));
        planes_json.push(Value::Object(po));
    }
    let mut root = Map::new();
    root.insert(
        "name".into(),
        Value::from(spec["name"].as_str().unwrap_or("")),
    );
    root.insert("num_planes".into(), Value::from(num_planes));
    root.insert("planes".into(), Value::Array(planes_json));
    let mut clicks_json = Vec::new();
    if let Some(clicks) = spec.get("clicks").and_then(Value::as_array) {
        for click in clicks {
            let face = click["face"].as_u64().unwrap() as usize;
            let point = vec3_from_json(&click["point"]);
            let only_plane = click
                .get("only_select_plane")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let tname = click
                .get("transform")
                .and_then(Value::as_str)
                .unwrap_or("identity");
            let found = measuring.get_feature(face, point, transforms[tname], only_plane);
            clicks_json.push(found.map_or(Value::Null, |f| feature_json(&f)));
        }
    }
    root.insert("clicks".into(), Value::Array(clicks_json));
    let pair_types = spec.get("pairs").cloned().unwrap_or(Value::from("none"));
    let mut transforms_json = Map::new();
    for (tname, tran) in &transforms {
        let world = build_world(&local_features, num_planes as usize, *tran);
        let wfeatures: Vec<Value> = world.iter().map(feature_json).collect();
        let pairs_json = if pair_types.as_str() == Some("none") {
            Vec::new()
        } else {
            build_pairs(&pair_types, &world)
        };
        let mut to = Map::new();
        to.insert("features".into(), Value::Array(wfeatures));
        to.insert("pairs".into(), Value::Array(pairs_json));
        transforms_json.insert(tname.clone(), Value::Object(to));
    }
    root.insert("transforms".into(), Value::Object(transforms_json));
    Value::Object(root)
}

fn build_world(
    local_features: &[Vec<SurfaceFeature>],
    num_planes: usize,
    tran: Transform3d,
) -> Vec<SurfaceFeature> {
    local_features
        .iter()
        .take(num_planes)
        .flat_map(|features| {
            features
                .iter()
                .map(move |feature| translate_feature(feature, features, tran))
        })
        .collect()
}

fn translate_feature(
    feature: &SurfaceFeature,
    features: &[SurfaceFeature],
    tran: Transform3d,
) -> SurfaceFeature {
    let mut f = feature.clone();
    if f.get_type() == SurfaceFeatureType::Plane {
        let wf = features
            .iter()
            .map(|pf| {
                let mut pf = pf.clone();
                pf.translate_transform(tran);
                pf
            })
            .collect();
        f.world_tran = tran;
        f.world_plane_features = Some(Arc::new(wf));
    }
    f.translate_transform(tran);
    f
}

fn build_pairs(pair_types: &Value, world: &[SurfaceFeature]) -> Vec<Value> {
    (0..world.len())
        .flat_map(|i| (i..world.len()).filter_map(move |j| pair_json(pair_types, world, i, j)))
        .map(Value::Object)
        .collect()
}

fn pair_json(
    pair_types: &Value,
    world: &[SurfaceFeature],
    i: usize,
    j: usize,
) -> Option<Map<String, Value>> {
    if pair_types.as_str() != Some("all")
        && !pair_selected(pair_types, world[i].get_type(), world[j].get_type())
    {
        return None;
    }
    let mut po = Map::new();
    po.insert("a".into(), Value::from(i));
    po.insert("b".into(), Value::from(j));
    po.insert(
        "xyz".into(),
        Value::Bool(can_set_xyz_distance(&world[i], &world[j])),
    );
    po.insert(
        "assembly".into(),
        assembly_json(&get_assembly_action(&world[i], &world[j])),
    );
    po.insert(
        "m_false".into(),
        measure_json(&get_measurement(&world[i], &world[j], false)),
    );
    po.insert(
        "m_true".into(),
        measure_json(&get_measurement(&world[i], &world[j], true)),
    );
    Some(po)
}
