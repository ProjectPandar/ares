use crate::options::mixed_gradient::GradientAnchor;

pub(super) struct Curve {
    anchors: Vec<GradientAnchor>,
    tangents: Vec<f64>,
}

impl Curve {
    pub(super) fn new(anchors: Vec<GradientAnchor>) -> Option<Self> {
        if anchors.is_empty() {
            return None;
        }
        let tangents = default_tangents(&anchors);
        Some(Self { anchors, tangents })
    }

    // FilamentMixer.cpp:357–402.
    pub(super) fn sample(&self, t: f64) -> f64 {
        let [first_x, first_y] = self.anchors[0].0;
        if t <= first_x {
            return first_y;
        }
        let [last_x, last_y] = self.anchors.last().unwrap().0;
        if t >= last_x {
            return last_y;
        }

        let i = self.anchors[1..]
            .iter()
            .position(|&([x, _], _)| t <= x)
            .unwrap();
        let ([x0, y0], [_, outgoing]) = self.anchors[i];
        let ([x1, y1], [incoming, _]) = self.anchors[i + 1];
        let h = (x1 - x0).max(1e-12);
        let left = outgoing.unwrap_or(self.tangents[i]);
        let right = incoming.unwrap_or(self.tangents[i + 1]);
        let u = (t - x0) / h;
        let u2 = u * u;
        let u3 = u2 * u;
        let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
        let h10 = u3 - 2.0 * u2 + u;
        let h01 = -2.0 * u3 + 3.0 * u2;
        let h11 = u3 - u2;
        (h00 * y0 + h10 * h * left + h01 * y1 + h11 * h * right).clamp(0.1, 0.9)
    }
}

// FilamentMixer.cpp:232–267.
fn default_tangents(anchors: &[GradientAnchor]) -> Vec<f64> {
    let secants: Vec<_> = anchors
        .array_windows()
        .map(|&[([x0, y0], _), ([x1, y1], _)]| (y1 - y0) / (x1 - x0).max(1e-12))
        .collect();
    let mut tangents = Vec::with_capacity(anchors.len());
    tangents.push(secants[0]);
    tangents.extend(secants.array_windows().map(|&[a, b]| 0.5 * (a + b)));
    tangents.push(*secants.last().unwrap());

    for (i, slope) in secants.into_iter().enumerate() {
        if slope == 0.0 {
            tangents[i] = 0.0;
            tangents[i + 1] = 0.0;
        } else {
            let a = tangents[i] / slope;
            let b = tangents[i + 1] / slope;
            let sum = a * a + b * b;
            if sum > 9.0 {
                let scale = 3.0 / sum.sqrt();
                tangents[i] = scale * a * slope;
                tangents[i + 1] = scale * b * slope;
            }
        }
    }
    tangents
}
