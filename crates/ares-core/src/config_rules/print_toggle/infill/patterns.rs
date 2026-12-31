use super::super::Toggle;

pub(super) fn centered_pattern(t: &Toggle<'_>, key: &str) -> bool {
    t.enum_is(key, "archimedeanchords") || t.enum_is(key, "octagramspiral")
}

pub(super) fn centered_fill(t: &Toggle<'_>, key: &str) -> bool {
    centered_pattern(t, key) || t.enum_is(key, "concentric") || t.enum_is(key, "spiralinset")
}

pub(super) fn multiline_pattern(t: &Toggle<'_>) -> bool {
    [
        "gyroid",
        "grid",
        "rectilinear",
        "tpmsd",
        "tpmsfk",
        "crosshatch",
        "honeycomb",
        "lateral-lattice",
        "lateral-honeycomb",
        "concentric",
        "cubic",
        "tri-hexagon",
        "alignedrectilinear",
        "lightning",
        "3dhoneycomb",
        "adaptivecubic",
        "supportcubic",
        "triangles",
        "quartercubic",
        "archimedeanchords",
        "hilbertcurve",
        "octagramspiral",
    ]
    .iter()
    .any(|token| t.enum_is("sparse_infill_pattern", token))
}

pub(super) fn adaptive_pattern(t: &Toggle<'_>) -> bool {
    ["gyroid", "tpmsd", "tpmsfk"]
        .iter()
        .any(|token| t.enum_is("sparse_infill_pattern", token))
}

pub(super) fn smoothable_pattern(t: &Toggle<'_>, multiline: i64) -> bool {
    if [
        "hilbertcurve",
        "octagramspiral",
        "lightning",
        "honeycomb",
        "3dhoneycomb",
        "concentric",
        "crosshatch",
    ]
    .iter()
    .any(|token| t.enum_is("sparse_infill_pattern", token))
    {
        return true;
    }
    multiline > 1
        && ["grid", "triangles", "tri-hexagon", "cubic"]
            .iter()
            .any(|token| t.enum_is("sparse_infill_pattern", token))
}

pub(super) fn separable_pattern(t: &Toggle<'_>) -> bool {
    [
        "monotonic",
        "monotonicline",
        "rectilinear",
        "alignedrectilinear",
        "zigzag",
        "crosszag",
        "lockedzag",
        "line",
        "grid",
        "triangles",
        "tri-hexagon",
        "cubic",
        "quartercubic",
        "honeycomb",
        "3dhoneycomb",
        "lateral-honeycomb",
        "lateral-lattice",
        "crosshatch",
        "tpmsd",
        "tpmsfk",
        "gyroid",
        "hilbertcurve",
        "archimedeanchords",
        "octagramspiral",
    ]
    .iter()
    .any(|token| t.enum_is("sparse_infill_pattern", token))
}
