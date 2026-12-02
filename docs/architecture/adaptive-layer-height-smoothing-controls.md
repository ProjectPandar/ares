# Smoothing controls for variable layer height

Match the smoothing controls in OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
`GLCanvas3D.cpp:421–458` offers Smooth, an integer Radius slider and numeric field, and Keep min.
`Slicing.hpp:169–176` defines radius 5 and Keep min off as the defaults. `GLCanvas3D.hpp:279–280,658`
stores the smoothing settings on the canvas's layer editor. Done and the toolbar toggle preserve
those settings for the next opening of the editor.

Keep radius and Keep min in the Prepare viewport and pass them into the popup. The slider and
numeric field edit the same integer radius from 1 to 10. Give the numeric field its own accessible
name, Radius value. Commit typed values on Enter or blur, round to the nearest integer and clamp
to the valid interval. Restore the current radius when the field is empty or invalid. Adjusting either
control prepares the next Smooth action. Smooth submits both values through the existing Plater
operation. `GLCanvas3D.cpp:422,805–813` dispatches that operation with the current settings.

Orca v2.5.0 passes a frame-local radius to the numeric widget at `GLCanvas3D.cpp:452`. The slider
writes through to `m_smooth_params.radius` at line 441. The browser field writes through to the same
setting as the slider so typing has the intended effect. The full-profile smoothing algorithm and
manual brush use their existing operations.

## Verification

Exercise the browser controls with the synthetic dome. Check the default value, the numeric bounds,
synchronization in both directions, and persistence across close and reopen. Generate an adaptive
profile, apply Smooth with the typed radius and Keep min, and save. Undo and use the slider to set
the same radius, then compare the complete saved profile from both paths. The existing default Smooth
workflow continues to compare its saved profile and slice schedule with the available reference output.
