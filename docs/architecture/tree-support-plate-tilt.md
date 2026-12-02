# Build plate tilt in tree overhang detection

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
routes Organic overhang detection through `TreeSupport::detect_overhangs`.
The Rust Organic and conventional tree generators share `SmartOverhangs` in
`project_slice/support_material/tree/overhangs`. The tilted lower outline
belongs in its first pass, before the support threshold offset and the
overhang difference (`Support/TreeSupport3D.cpp:3527–3530`,
`Support/TreeSupport.cpp:773–787,925–986`).

The profile's Y angle gives the X slope and its X angle gives the Y slope.
Clamp each angle to ±89° before taking the tangent. When a slope exceeds
epsilon in magnitude, multiply by the lower layer height and truncate in
scaled coordinates. Apply that shift to the lower extrudable contours and
holes. The belt floor supplies its own shear shift and takes precedence over
the profile slope. Normal support has its own overhang detector, scoped to
`Support/SupportMaterial.cpp:1475–1517`. See also
`Support/SupportCommon.cpp:2195–2198`.

Compare whole Native, public slice API, and CLI G-code for the K1 Organic
cantilever at 0° and 25° Y tilt. Both inputs must match Native, and the two
Native support extrusion paths must differ.

`PrintObject::is_support_necessary` calls the same detector in check-only
mode. Its early return follows the cantilever calculation, so the non-belt
support-necessity check uses the same slope. A stepped 6.6 mm ledge printed
with support disabled triggers a cantilever warning at 0° and clears it at
25° Y tilt. Compare the warning through the slice API and CLI diagnostics.
See `PrintObject.cpp:966–986,5292–5305` and `Support/TreeSupport.cpp:1038–1084`.
