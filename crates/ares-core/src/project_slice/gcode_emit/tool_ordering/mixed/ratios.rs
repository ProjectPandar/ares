pub(super) fn parse(wire: &str, count: usize, split_fixed: bool) -> Option<Vec<f64>> {
    if split_fixed && wire.is_empty() {
        return Some(vec![1.0 / count as f64; count]);
    }
    let tokens = wire.split_terminator(',').map(|token| {
        token
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
    });
    let mut ratios: Vec<_> = if split_fixed {
        tokens.collect::<Option<_>>()?
    } else {
        tokens.flatten().collect()
    };
    if ratios.len() != count {
        if split_fixed {
            return None;
        }
        ratios = vec![1.0 / count as f64; count];
    } else {
        let sum: f64 = ratios.iter().sum();
        if (sum - 1.0).abs() > 1e-6 {
            for ratio in &mut ratios {
                *ratio /= sum;
            }
        }
    }
    if split_fixed {
        return Some(ratios);
    }
    snap(&mut ratios);
    Some(ratios)
}

/// `ToolOrdering.cpp:2301–2309`: snap and renormalize whole-layer ratios only.
fn snap(ratios: &mut [f64]) {
    for ratio in ratios.iter_mut() {
        let original = *ratio;
        let mut error = 1.0;
        for denominator in 1..=10 {
            let denominator = f64::from(denominator);
            let candidate = (original * denominator).round() / denominator;
            let candidate_error = (candidate - original).abs();
            if candidate_error < error {
                error = candidate_error;
                *ratio = candidate;
            }
        }
    }
    let sum: f64 = ratios.iter().sum();
    if sum > 0.0 {
        for ratio in ratios.iter_mut() {
            *ratio /= sum;
        }
    }
}
