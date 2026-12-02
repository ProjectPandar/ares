# Smoothing controls for variable layer height

Match the smoothing controls in OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
`GLCanvas3D.cpp:421–458` offers Smooth, an integer Radius slider and numeric field, and Keep min.
`Slicing.hpp:169–176` defines radius 5 and Keep min off as the defaults. `GLCanvas3D.hpp:279–280,658`
stores the smoothing settings on the canvas's layer editor. Done and the toolbar toggle preserve
those settings for the next opening of the editor.

Keep radius and Keep min in the Prepare viewport and pass them into the popup. The radius slider
writes an integer from 1 to 10. Ctrl+click opens the slider's own numeric editing mode. Commit on
Enter or blur and clamp the integer to the slider bounds. Restore the current radius for an empty
or invalid value. The adjacent Radius value field allows temporary typing and restores the radius
on exit. Smooth submits the saved settings through the existing Plater operation.

`GLCanvas3D.cpp:432` initializes a local radius each frame. At lines 439–442, a successful change
from `ImGui::BBLSliderScalar` is clamped and written to `m_smooth_params.radius`. The widget's
Ctrl+click path returns `TempInputScalar`'s change flag (`deps_src/imgui/imgui_widgets.cpp:3787–3805`).
`TempInputScalar` writes the parsed value to the supplied pointer and reports whether it changed
(lines 4126–4146). The adjacent `ImGui::BBLDragScalar` also calls `TempInputScalar` (lines 2987–2995).
`GLCanvas3D.cpp:452` discards that widget's return value, so its changes expire with the frame-local
radius. Smooth dispatches a copy of the saved settings at `GLCanvas3D.cpp:421–422`. These widgets
are called directly. `ImGuiWrapper.cpp:1123–1125` wraps the separate `BBLSliderScalarIn` function.

## Verification

Exercise the browser controls with the synthetic dome. Check that the adjacent field restores the
current radius on Enter and blur. Verify numeric bounds in the slider's editing mode, and verify that
radius and Keep min persist across close and reopen. Generate an adaptive profile, apply Smooth with
the value typed into the slider and Keep min, and save. Undo and use the range input to set the same
radius, then compare the complete saved profile from both paths. The existing default Smooth workflow
continues to compare its saved profile and layer schedule with the available reference output.
