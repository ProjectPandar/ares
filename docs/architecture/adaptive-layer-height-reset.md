# Reset eligibility for variable layer height

Port `libslic3r/Slicing.cpp:883–914` (`check_object_layers_fixed`) from OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` to `ares-core/src/project_slice/profile`. Orca uses the
predicate to disable Reset in `GLCanvas3D.cpp:475–479`. Resolve the effective profile and slicing
parameters through the same initialization as the brush so imported profiles, explicit ranges and
active preset overrides are reflected in the decision (`GLCanvas3D.cpp:815–822,854–859`,
`PrintObject.cpp:4604–4629`).

With `EPSILON = 1e-4` and the strict absolute comparison in `libslic3r.h:320–323`:

1. Accept only four or eight scalar values (two or four pairs) with a zero origin. In either shape,
   the first two thicknesses must agree. In the four-pair shape, the middle Z positions must be
   exactly equal and the final two thicknesses must agree.
2. Require the second knot at or above half the first-layer thickness plus epsilon, and its
   thickness within epsilon of the first-layer thickness.
3. A midpoint for the next layer above the object top passes. Otherwise require the midpoint to
   lie at or above the penultimate Z plus epsilon and the final thickness to match nominal.

Expose the predicate result in the Plater brush view and carry it through the existing WASM and
worker request. Disable Reset while there is no current view or its effective profile is fixed.
Refresh eligibility when the selected object, resolved settings, or stored profile changes.
Guard the Reset action against a stale view and the fixed-profile case before taking a snapshot
or initiating a write. A real Reset takes one snapshot, clears the stored profile and invalidates
cached slicing. Reload the editor view after the edit. Undo restores the prior saved profile.
This follows `GLCanvas3D.cpp:786–793,2301–2307` for the accepted action.

## Verification

- Use the public Plater brush view on synthetic archives to check fixed generated and stored
  profiles, a short object with no second-layer midpoint, and visible profiles with different
  thicknesses or extra knots.
- From the browser, slice the untouched dome and open the editor. Reset is disabled, the cached
  slice remains available, and undo preserves the selection and cached slice with empty history.
  Generate an adaptive profile, apply Smooth, and verify Reset is enabled. Reset clears the
  saved profile, restores the fixed slice schedule and disables the control. The next undo
  restores the smoothed saved profile. Run the expectations against the accepted baseline
  before implementing the changes.
