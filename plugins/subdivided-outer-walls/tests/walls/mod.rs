use crate::fixture;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Wall {
    Inner,
    Outer,
}

#[derive(Debug)]
struct Layer {
    z: f64,
    passes: Vec<Pass>,
}

#[derive(Debug)]
struct Pass {
    wall: Wall,
    z: f64,
    height: f64,
    seam: [f64; 2],
    min: [f64; 2],
    max: [f64; 2],
    distance: f64,
    extrusion: f64,
}

impl Pass {
    fn verify(&self, base: &Self, (z, height, ratio): (f64, f64, f64)) {
        assert_eq!(self.wall, base.wall, "wall role changed");
        assert!((self.z - z).abs() < 1e-6, "wall Z: {} != {z}", self.z);
        assert!(
            (self.height - height).abs() < 1e-6,
            "bead height: {} != {height}",
            self.height
        );
        assert_eq!(self.seam, base.seam, "the aligned seam moved");
        assert_eq!(
            (self.min, self.max),
            (base.min, base.max),
            "the XY outline changed"
        );
        assert!(
            (self.distance - base.distance).abs() < 0.02,
            "the printed outline length changed"
        );
        let actual = (self.extrusion / self.distance) / (base.extrusion / base.distance);
        assert!(
            (actual - ratio).abs() < 0.01,
            "wall flow ratio: {actual} != {ratio}"
        );
    }
}

fn parse(gcode: &[u8]) -> Vec<Layer> {
    let mut layers = Vec::<Layer>::new();
    let mut wall = None;
    let mut height = 0.0;
    let mut position = [0.0_f64; 3];
    for line in std::str::from_utf8(gcode).unwrap().lines() {
        if let Some(z) = line.strip_prefix(";Z:") {
            layers.push(Layer {
                z: z.parse().unwrap(),
                passes: Vec::new(),
            });
        } else if let Some(feature) = line.strip_prefix(";TYPE:") {
            wall = match feature {
                "Inner wall" => Some(Wall::Inner),
                "Outer wall" => Some(Wall::Outer),
                _ => None,
            };
        } else if let Some(value) = line.strip_prefix(";HEIGHT:") {
            height = value.parse().unwrap();
        }
        let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
        if !matches!(words.next(), Some("G0" | "G1")) {
            continue;
        }
        let from = position;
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
        let dx = position[0] - from[0];
        let dy = position[1] - from[1];
        let distance = dx.hypot(dy);
        let Some(wall) = wall.filter(|_| distance > 0.0 && extrusion > 0.0) else {
            continue;
        };
        assert_eq!(
            from[2], position[2],
            "the nozzle must reach the plane before extruding"
        );
        assert!(
            dx == 0.0 || dy == 0.0,
            "a prism face path must be axis aligned"
        );
        let passes = &mut layers
            .last_mut()
            .expect("a wall follows the layer marker")
            .passes;
        if passes
            .last()
            .is_none_or(|pass| (pass.wall, pass.z) != (wall, position[2]))
        {
            let seam = [from[0], from[1]];
            passes.push(Pass {
                wall,
                z: position[2],
                height,
                seam,
                min: seam,
                max: seam,
                distance: 0.0,
                extrusion: 0.0,
            });
        }
        let pass = passes.last_mut().unwrap();
        assert_eq!(pass.height, height, "a pass must have constant bead height");
        for (axis, value) in position[..2].iter().copied().enumerate() {
            pass.min[axis] = pass.min[axis].min(value);
            pass.max[axis] = pass.max[axis].max(value);
        }
        pass.distance += distance;
        pass.extrusion += extrusion;
    }
    layers
}

pub fn verify(base: &[u8], edited: &[u8]) {
    let base = parse(base);
    let edited = parse(edited);
    let summary = format!("unattached {base:#?}\nselected {edited:#?}\n");
    fixture::retain("wall-summary.txt", summary.as_bytes());
    for layers in [&base, &edited] {
        let markers: Vec<_> = layers.iter().map(|layer| layer.z).collect();
        assert_eq!(markers, fixture::NOMINAL_Z, "nominal layer markers changed");
    }
    for (index, (base, edited)) in base.iter().zip(&edited).enumerate() {
        let [base_inner, base_outer] = base.passes.as_slice() else {
            panic!("the unedited prism needs one inner and one outer pass");
        };
        assert_eq!(
            (base_inner.wall, base_outer.wall),
            (Wall::Inner, Wall::Outer)
        );
        let z = fixture::NOMINAL_Z[index];
        if index == 0 {
            let [inner, outer] = edited.passes.as_slice() else {
                panic!("first-layer walls must not be subdivided");
            };
            inner.verify(base_inner, (z, 0.2, 1.0));
            outer.verify(base_outer, (z, 0.2, 1.0));
        } else {
            let [lower, inner, upper] = edited.passes.as_slice() else {
                panic!(
                    "nominal layer {} must emit lower outer, inner, and upper outer passes; got {} passes",
                    index + 1,
                    edited.passes.len()
                );
            };
            lower.verify(base_outer, (z - 0.1, 0.1, 0.526));
            inner.verify(base_inner, (z, 0.2, 1.0));
            upper.verify(base_outer, (z, 0.1, 0.526));
        }
    }
}
