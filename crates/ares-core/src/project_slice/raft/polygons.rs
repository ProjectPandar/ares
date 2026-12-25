//! Raft polygon chain, ported from the raft-only path of upstream
//! `generate_raft_base` (`OrcaSlicer/src/libslic3r/Support/SupportCommon.cpp:244-390`)
//! and the layer-0 contact derivation:
//!
//! 1. overhangs for layer 0 = the first object layer `lslices`
//!    (`top_contact_layers`, `SupportMaterial.cpp:2130-2145`).
//! 2. `contact_polygons = expand(overhangs, raft_expansion)`
//!    (`detect_contacts` layer_id==0, `SupportMaterial.cpp:1573-1577`).
//! 3. `contacts->polygons = SupportPattern(contact).extract_support(
//!    expansion_to_slice, fill_holes=true)`, dispatching Grid/Snug through
//!    `SupportMaterial.cpp:923-936` (`fill_contact_layer` else-branch —
//!    `reduce_interfaces` is false at layer 0, `SupportMaterial.cpp:1861-1887`).
//! 4. `interface_polygons = expand(contacts, inflate_factor_fine,
//!    jtSquare)` (`SupportCommon.cpp:295-331`); fine = 0.5mm when
//!    `raft_layers > 1`, else EPSILON.
//! 5. `base = union(interface_polygons)` (no support columns in the
//!    raft-only path, `:347-359`).
//! 6. 1st layer polygons = `base`, further expanded by
//!    `max(0, raft_first_layer_expansion - fine)` (`:279-281`, `:366-371`).

use crate::geometry::support_grid::SupportGridParams;
use crate::geometry::{
    CoordinateScale, ExPolygon, JoinType, Polygon, offset_paths, union_polygons_paths,
};
use crate::project_slice::support_material::SupportPattern;

/// Scaled millimeters (`scale_`).
const INFLATE_FACTOR_FINE_MM: f64 = 0.5;

#[derive(Clone, Copy, Debug)]
pub(crate) struct RaftPolygonScale {
    /// Lattice units per millimetre (`CoordinateScale::factor()`).
    pub(crate) units_per_mm: f64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct RaftPolygons {
    /// 1st print layer polygons (may be expanded beyond `base`).
    pub(crate) first_layer: Vec<Polygon>,
    /// Base raft layer polygons (layers 1..base_raft_layers).
    pub(crate) base: Vec<Polygon>,
    /// Interface raft layer polygons (layers 1..interface_raft_layers).
    pub(crate) interface: Vec<Polygon>,
    /// Contact layer polygons (from top_contacts).
    pub(crate) contact: Vec<Polygon>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RaftPolygonParams {
    /// `scaled<float>(raft_expansion)` (`SupportMaterial.cpp:1579`):
    /// a float lattice value, not integerized.
    pub(crate) raft_expansion: f64,
    /// `float(scale_(raft_first_layer_expansion))`
    /// (`SupportCommon.cpp:288`): a float lattice value.
    pub(crate) first_layer_expansion: f64,
    pub(crate) raft_layers: usize,
    pub(crate) grid: SupportGridParams,
    pub(crate) scale: RaftPolygonScale,
    pub(crate) coordinate_scale: CoordinateScale,
}

pub(crate) fn raft_polygons(
    first_layer_lslices: &[ExPolygon],
    params: &RaftPolygonParams,
) -> Result<RaftPolygons, crate::geometry::ClipperError> {
    // 1) Layer-0 overhangs: the whole first object layer.
    let mut overhangs = Vec::new();
    for expolygon in first_layer_lslices {
        overhangs.push(expolygon.contour().clone());
        overhangs.extend(expolygon.holes().iter().cloned());
    }
    if overhangs.is_empty() {
        return Ok(RaftPolygons::default());
    }

    // 2) Expand for stability (`detect_contacts:1576`).
    let contacts_input = if params.raft_expansion > 0.0 {
        offset_paths(
            &overhangs,
            params.raft_expansion as f32,
            JoinType::Miter,
            3.0,
        )?
    } else {
        overhangs
    };

    // 3) Grid/Snug stretching of the contact silhouette.
    let pattern = SupportPattern::new(&contacts_input, &[], &params.grid, params.coordinate_scale)?;
    let contact =
        pattern.extract_support(&contacts_input, &[], params.grid.expansion_to_slice, true);

    // 4) Interface expansion with `SUPPORT_SURFACES_OFFSET_PARAMETERS`
    // (`SupportCommon.cpp:449,475-480`).
    let fine = if params.raft_layers > 1 {
        (INFLATE_FACTOR_FINE_MM * params.scale.units_per_mm) as f32
    } else {
        0.0
    };
    let interface = if fine > 0.0 {
        offset_paths(&contact, fine, JoinType::Square, 0.0)?
    } else {
        contact.clone()
    };

    // 5) `base = union_(base, interface_polygons)` (`SupportCommon.cpp:505`; raft-only: no columns).
    let base = union_polygons_paths(&interface)?;

    // 6) `first_layer = union_(first_layer, base)`, then the default `expand`
    // (`SupportCommon.cpp:515-516`).
    let first_layer = union_polygons_paths(&base)?;
    let first_inflate = (params.first_layer_expansion as f32 - fine).max(0.0);
    let first_layer = if first_inflate > 0.0 {
        offset_paths(&first_layer, first_inflate, JoinType::Miter, 3.0)?
    } else {
        first_layer
    };

    Ok(RaftPolygons {
        first_layer,
        base,
        interface,
        contact,
    })
}
