/// `ToolOrdering.cpp:2301–2309`: snap and renormalize whole-layer ratios only.
pub(super) fn snap(ratios: &mut [f64]) {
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
