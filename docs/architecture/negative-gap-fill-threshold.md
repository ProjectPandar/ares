# Negative filter_out_gap_fill threshold

`filter_out_gap_fill` is declared as `coFloat` with default `0` and no minimum
(`PrintConfig.cpp:4396-4403`). In the classic perimeter generator the gap-fill
filter is a literal length comparison (`PerimeterGenerator.cpp:2003-2007`):

    polylines.erase(std::remove_if(polylines.begin(), polylines.end(),
        [&](const ThickPolyline& p) {
            return p.length() < scale_(config->filter_out_gap_fill.value);
        }), polylines.end());

A negative threshold scales to a negative length; every polyline length is
non-negative, so `p.length() < negative` is false for every gap polyline and
none is erased. Native therefore accepts `--filter-out-gap-fill -1` and slices
as if no gap fill were filtered, while Ares currently rejects the value in
`gap_extrusion/preflight.rs::validate_threshold` with
`invalid Orca option filter_out_gap_fill` (exit 1).

Ares must keep only the non-finite guard in `validate_threshold` and accept
negative finite thresholds. The downstream retention predicates already match
the upstream predicate for a negative scaled threshold:
`gap_extrusion.rs::retention_mask` retains `polyline.length() >= threshold`,
and `fill_entities/gap_residual.rs` retains `polyline.length() >= minimum_length`;
both retain every polyline when the threshold is negative. The parity row is
`mk4-stock.3mf` with `--filter-out-gap-fill -1`, asserting Native/Ares G-code
equality (generator-banner normalisation only), report and exit parity in both
lanes.
