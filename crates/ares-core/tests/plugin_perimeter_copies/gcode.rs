use ares_core::ExtrusionRole;

#[derive(Debug)]
pub struct Export {
    pub layer_z: Vec<f64>,
    pub layers: Vec<Vec<Pass>>,
}

impl Export {
    pub fn order(&self, layer: usize) -> Vec<(ExtrusionRole, f64)> {
        self.layers[layer]
            .iter()
            .map(|pass| (pass.role, pass.z))
            .collect()
    }
}

#[derive(Debug)]
pub struct Pass {
    pub role: ExtrusionRole,
    z: f64,
    start: [f64; 2],
    min: [f64; 2],
    max: [f64; 2],
    height: f64,
    distance: f64,
    extrusion: f64,
    planar: bool,
}

impl Pass {
    pub fn flow_ratio(&self, base: &Self) -> f64 {
        (self.extrusion / self.distance) / (base.extrusion / base.distance)
    }

    pub fn assert_flow_ratio(&self, base: &Self, expected: f64, label: &str) {
        let actual = self.flow_ratio(base);
        assert!(
            (actual - expected).abs() < 0.01,
            "{label}: expected ratio {expected}, got {actual}"
        );
    }

    pub fn assert_outline(&self, base: &Self) {
        assert!(
            self.planar,
            "the nozzle must reach the plane before extruding"
        );
        assert_eq!(self.start, base.start, "fixed seam moved");
        assert_eq!(
            (self.min, self.max),
            (base.min, base.max),
            "XY outline changed"
        );
    }

    pub fn assert_unmodified(&self, base: &Self) {
        assert_eq!((self.role, self.z), (base.role, base.z));
        assert_eq!(
            (self.min, self.max),
            (base.min, base.max),
            "unmodified wall outline"
        );
        self.assert_height(base.height);
        self.assert_flow_ratio(base, 1.0, "unmodified wall flow");
    }

    pub fn assert_height(&self, expected: f64) {
        assert!(
            (self.height - expected).abs() < 1e-5,
            "bead height: expected {expected}, got {}",
            self.height
        );
    }
}

pub fn parse(gcode: &[u8]) -> Export {
    let mut out = Export {
        layer_z: Vec::new(),
        layers: Vec::new(),
    };
    let mut role = None;
    let mut height = 0.0;
    let mut position = [0.0_f64; 3];
    for line in std::str::from_utf8(gcode).unwrap().lines() {
        if let Some(z) = line.strip_prefix(";Z:") {
            out.layer_z.push(z.parse().unwrap());
            out.layers.push(Vec::new());
        } else if let Some(feature) = line.strip_prefix(";TYPE:") {
            role = match feature {
                "Inner wall" => Some(ExtrusionRole::Perimeter),
                "Outer wall" => Some(ExtrusionRole::ExternalPerimeter),
                _ => None,
            };
        } else if let Some(bead_height) = line.strip_prefix(";HEIGHT:") {
            height = bead_height.parse().unwrap();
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
        let distance = (position[0] - start[0]).hypot(position[1] - start[1]);
        let Some(role) = role.filter(|_| extrusion > 0.0 && distance > 0.0) else {
            continue;
        };
        let passes = out
            .layers
            .last_mut()
            .expect("a wall follows a layer marker");
        if passes
            .last()
            .is_none_or(|pass| (pass.role, pass.z) != (role, position[2]))
        {
            let start = [start[0], start[1]];
            passes.push(Pass {
                role,
                z: position[2],
                start,
                min: start,
                max: start,
                height,
                distance: 0.0,
                extrusion: 0.0,
                planar: true,
            });
        }
        let pass = passes.last_mut().unwrap();
        pass.planar &= start[2] == position[2];
        for (axis, value) in position[..2].iter().copied().enumerate() {
            pass.min[axis] = pass.min[axis].min(value);
            pass.max[axis] = pass.max[axis].max(value);
        }
        pass.distance += distance;
        pass.extrusion += extrusion;
    }
    out
}

pub fn retain(case: &str, name: &str, bytes: &[u8]) {
    if let Some(root) = std::env::var_os("ARES_PERIMETER_COPY_ARTIFACTS") {
        let path = std::path::PathBuf::from(root).join(case);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join(name), bytes).unwrap();
    }
}
