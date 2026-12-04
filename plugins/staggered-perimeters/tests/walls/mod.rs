use crate::fixture::{NOMINAL_Z, retain};

const ODD_Z: [f64; 5] = [0.3, 0.5, 0.7, 0.8, 1.1];
const ODD_FLOW: [f64; 5] = [1.0, 1.5, 1.0, 0.5, 1.0];
const CENTER: f64 = 115.0;
const WALL_RADII: [f64; 3] = [4.775, 4.368, 3.961];

#[derive(Debug)]
struct Layer {
    nominal_z: f64,
    order: Vec<usize>,
    walls: [Wall; 3],
}

impl Layer {
    fn new(nominal_z: f64) -> Self {
        Self {
            nominal_z,
            order: Vec::new(),
            walls: Default::default(),
        }
    }
}

#[derive(Debug, Default)]
struct Wall {
    extrusion: f64,
    distance: f64,
    heights: Vec<f64>,
}

fn layers(gcode: &[u8]) -> Vec<Layer> {
    let mut layers: Vec<Layer> = Vec::new();
    let mut wall_feature = false;
    let mut position = [0.0_f64; 3];
    for line in std::str::from_utf8(gcode).unwrap().lines() {
        if let Some(z) = line.strip_prefix(";Z:") {
            layers.push(Layer::new(z.parse().unwrap()));
        }
        if let Some(feature) = line.strip_prefix(";TYPE:") {
            wall_feature = matches!(feature, "Inner wall" | "Outer wall");
        }
        let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
        if !matches!(words.next(), Some("G0" | "G1")) {
            continue;
        }
        let start = position;
        let mut extrusion = 0.0;
        for word in words {
            match word.split_at(1) {
                ("X", value) => position[0] = value.parse().unwrap(),
                ("Y", value) => position[1] = value.parse().unwrap(),
                ("Z", value) => position[2] = value.parse().unwrap(),
                ("E", value) => extrusion = value.parse().unwrap(),
                _ => {}
            }
        }
        let dx = position[0] - start[0];
        let dy = position[1] - start[1];
        let distance = dx.hypot(dy);
        if !wall_feature || extrusion <= 0.0 || distance < 2.0 {
            continue;
        }
        let layer = layers
            .last_mut()
            .expect("wall motion follows a layer marker");
        // Long straight prism sides identify their wall by the constant XY axis.
        let radius = if dx.abs() < 0.01 {
            (position[0] - CENTER).abs()
        } else if dy.abs() < 0.01 {
            (position[1] - CENTER).abs()
        } else {
            panic!("unexpected diagonal on a prism wall: {line}");
        };
        let inset = WALL_RADII
            .iter()
            .position(|expected| (radius - expected).abs() < 0.15)
            .unwrap_or_else(|| panic!("unexpected prism wall radius {radius}: {line}"));
        if layer.order.last() != Some(&inset) {
            layer.order.push(inset);
        }
        let wall = &mut layer.walls[inset];
        wall.extrusion += extrusion;
        wall.distance += distance;
        if wall.heights.last() != Some(&position[2]) {
            wall.heights.push(position[2]);
        }
    }
    layers
}

pub fn verify(clean: &[u8], selected: &[u8]) {
    let clean = layers(clean);
    let selected = layers(selected);
    let receipt = format!("unattached {clean:#?}\nselected {selected:#?}\n");
    retain("wall-summary.txt", receipt.as_bytes());
    for export in [&clean, &selected] {
        let markers: Vec<_> = export.iter().map(|layer| layer.nominal_z).collect();
        assert_eq!(markers, NOMINAL_Z, "the nominal layer schedule changed");
    }
    assert!(
        clean.iter().any(|layer| layer.order.last() != Some(&1)),
        "fixture does not distinguish the reorder"
    );
    for (index, (base, edited)) in clean.iter().zip(&selected).enumerate() {
        let layer = index + 1;
        for (inset, (before, after)) in base.walls.iter().zip(&edited.walls).enumerate() {
            assert!(
                before.distance > 0.0 && after.distance > 0.0,
                "missing wall: layer {layer}, inset {inset}"
            );
            assert_eq!(
                before.heights,
                [NOMINAL_Z[index]],
                "base wall not planar at nominal Z"
            );
            let (expected_z, expected_flow) = if inset == 1 {
                (ODD_Z[index], ODD_FLOW[index])
            } else {
                (NOMINAL_Z[index], 1.0)
            };
            assert_eq!(
                after.heights,
                [expected_z],
                "staggered physical wall Z: layer {layer}, inset {inset}"
            );
            let ratio = (after.extrusion / after.distance) / (before.extrusion / before.distance);
            assert!(
                (ratio - expected_flow).abs() < 0.01,
                "wall flow on layer {layer}, inset {inset}: expected {expected_flow}, got {ratio}"
            );
        }
        let mut expected_order = base.order.clone();
        expected_order.sort_by_key(|inset| inset % 2);
        assert_eq!(
            edited.order, expected_order,
            "stable even-before-odd wall order on layer {layer}"
        );
    }
}
