# Manual layer-height brush

Port the OrcaSlicer v2.5.0 `libslic3r` brush at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
`Slicing.hpp:182–196` defines the four edit actions and `Slicing.cpp:528–721` owns their behavior.
The brush extends the selected-object editor described in
[Object adaptive layer-height generation](adaptive-layer-height-generation.md#web-variable-layer-height-editor).

## Core operation

Expose `ares_core::adjust_layer_height_profile(&Project, object_index, profile, edit) -> Result<Vec<f64>, SliceError>`
from `project_slice/profile`, alongside the existing Adaptive and Smooth operations. The zero-based
object index selects the same resolved object, extruders, slicing parameters and float object maximum
used by those operations. The profile is an alternating `&[f64]` of Z and layer thickness in mm.
A `LayerHeightEditStamp` supplies `z`, `delta` and `band_width` as `f64` and a `LayerHeightEditAction`
of Increase, Decrease, Reduce or Smooth. The call returns the unrounded profile without mutating
the project. The Plater initializes its draft through the existing stored-profile and range
selection with the active slicing presets. (`GLCanvas3D.cpp:778–783,854–859`, `PrintObject.cpp:4604–4629`)

| Behavior | OrcaSlicer source |
| --- | --- |
| Restrict the center to the inclusive interval from the fixed first object-layer height (or zero when variable) to the uncompensated object top. Interpolate at the center using the first next Z strictly above it, so the last equal knot supplies the height at a step. Skip the stamp when its center is in any explicit range expanded by that interpolated thickness on both ends. | `Slicing.hpp:43–54`, `Slicing.cpp:537–567`, `libslic3r.h:313–316` |
| Decrease negates the supplied delta. Increase and Decrease limit the signed step against the applicable min or max at the center and skip at the corresponding epsilon limit. Reduce and Smooth take the magnitude, limit it to the center's distance from nominal, and skip below epsilon. | `Slicing.cpp:569–595`, `libslic3r.h:57` |
| Begin at `max(variable_start, z - width / 2)`, end before `z + width / 2`, and advance in `0.1` mm steps limited to the exact object top. Keep the prefix below the band and the unprocessed suffix. Interpolate the old profile, replace duplicate or epsilon-close samples in the band, and preserve the zero origin and top endpoint. Leave the upper band edge independent of object height so a near-top stroke can change the top thickness. | `Slicing.cpp:597–622,649–685,709–719` |
| Increase and Decrease add the signed delta with weight `0.5 + 0.5 * cos(2π * (sample_z - z) / width)` strictly inside the band. Reduce moves each sample toward nominal by at most the weighted delta. Clamp each resampled thickness to the configured interval. | `Slicing.cpp:623–649` |
| Brush Smooth resamples and clamps first, then does six passes over the resampled interior. Each pass reads the previous pass and blends each sample with the mean of its neighbors using half the edit weight. The preserved prefix and suffix and the exact top when sampled supply neighbors at the edges. | `Slicing.cpp:640–649,676–706` |

Validate the explicit public inputs at the seam. Require finite values, a positive width, and at least
two complete pairs with a zero origin, nondecreasing Z, positive thicknesses and a last Z within the
upstream epsilon of the object top. Equal Z pairs represent steps. An out-of-span center on a valid
profile returns the profile unchanged. If resampling would have no prefix anchor, return an input
error. The native unsigned `idx -= 2` has no defined predecessor in that case.
(`Slicing.cpp:537–546,597–610,709–719`)

## Plater and web editor

Add a vertical bar to the existing `web/app/src/viewport/LayerHeightPopup.tsx` flow. Use the dialog's
existing tokens, show the selected object's effective thickness curve and nominal line, and highlight
the active Z band. Z increases from bottom to top. Compute brush Z from the bar's content rect
with `object_max_z * (bottom - pointer_y - 1) / (bottom - top)`, using CSS pixels for the web rect
and the upstream float arithmetic for the brush coordinates. A captured pointer outside the vertical
span can produce a center that the core skips. (`GLCanvas3D.cpp:527–534,632–690,12065–12079`)

| Input on the bar | Action |
| --- | --- |
| Left drag | Decrease thickness, **Add detail** |
| Right drag | Increase thickness, **Remove detail** |
| Shift + left drag | Reduce toward nominal, **Reset to base** |
| Shift + right drag | Smooth locally, **Smoothing** |

Show the shortcuts beside the bar. The band width starts at `2.0f` mm and each stamp uses `0.005f` mm
of strength, promoted from float to double at the core call. A wheel notch toward the top increases
the width by 10 percent and the reverse reduces it by 10 percent. Normalize the wheel input to signed
notches, multiply the width by `1 + 0.1 * notches` in float arithmetic and clamp to `1.5–10` mm.
Consume the context menu and wheel on the bar.
(`GLCanvas3D.hpp:301–307`, `GLCanvas3D.cpp:462–469,4561–4574,778–783,12072–12078`)

Capture the pointer on press. Apply one stamp immediately and one per drag event at its current Z
and action, restarting the 100 ms repeat after each stamp. A stationary repeat uses the last Z and
action. Accumulate ordered stamps against the in-memory draft and update the displayed curve and
band. On release, end the repeat and take one `Variable layer height - Manual edit` snapshot before
replacing the stored profile. Invalidate the cached slice once. This includes a completed gesture whose stamps
left the draft unchanged. Discard the draft on browser pointer cancellation, editor exit or a change
of selected object, project or resolved settings. (`GLCanvas3D.cpp:329–355,4621–4625,5087–5097,5275–5285,5393–5408,844–851,12065–12086`, `GLCanvas3D.hpp:1638–1639`)

Use `ares-core/src/plater/layer_height.rs` to resolve the object and settings once for the draft and
apply the same core implementation to each stamp. Extend the session adapter in
`ares-wasm/src/plater/layer_height.rs` and the existing `ares-wasm-js` session protocol to read the
plot data, apply stamps and accept or discard the draft. The web state in `state/layerHeight.ts`
serializes those requests for the active object and takes the existing snapshot immediately before
acceptance. The adapter stores accepted pairs on the existing object profile, which the current
slicing and 3MF save paths already consume. (`GLCanvas3D.cpp:778–783,844–859`,
`Format/bbs_3mf.cpp:7946–7978`)

The web plot follows Orca's Z-by-thickness line. Follow-on rendering scope is the separate planned-layer
color texture and 3D model shader. (`GLCanvas3D.cpp:632–690,721–773,815–841`, `Slicing.cpp:916–1026`)

## Verification

- Exercise the public core operation on an authored profile with a fixed first layer, a near-top
  stamp, a repeated Z and a configured range. Check all four actions through complete ordered profiles
  with independent reference values. Cover saturation, the range guard, out-of-span no-ops, reduction
  without crossing nominal, and Smooth's preserved neighbors. Also cover the public input error for
  a variable first layer and a band with no preceding knot.
- For independent action parity, use the stock v2.5.0 GUI in an isolated X11 display with the synthetic
  dome. Fix the display geometry and record the canvas bounds and delivered pointer positions. Drive
  left, right, Shift + left and Shift + right strokes with one press and one move each. Choose centers
  where the Reduce and Smooth strokes encounter a non-nominal height from earlier strokes. Keep the
  interval between events below 100 ms and save after each stroke via Save As. Replay the recorded
  centers, action order, float width and strength through the public core API, starting from the
  effective profile of the same fixture. Repeat from a fresh import and require identical saved
  `Metadata/layer_heights_profile.txt` members across runs. Compare each Ares profile to its complete
  GUI member at the archive's `%f` precision. If the GUI sequence cannot produce repeatable members,
  use a local upstream build with `printf` traces of the input profile, applied stamps and returned
  profile, then replay and compare against those traces. Keep Native outputs external to the repository.
  (`GLCanvas3D.cpp:12065–12086`, `Format/bbs_3mf.cpp:7946–7978`)
- In the desktop Playwright editor, start from the synthetic dome with a cached slice. Drag on the
  bar and use a controlled clock to exercise the stationary repeat. Observe the draft, then release
  and verify slice invalidation, the saved profile, and the ordered Z and HEIGHT schedule of a fresh
  slice. Compare the saved pairs to the same stamps through the public core interface and verify
  that a single undo restores the pre-stroke profile. Exercise right/Shift action dispatch and width
  adjustment through a second stroke, and cancellation through a gesture whose persisted profile
  stays at its pre-stroke state.
- Replay the accepted profile through the existing paired slicing test in official and seeded modes.
  Compare the complete ordered G-code with the existing timestamp normalization. This exercises the
  profile consumer on the same archive in Ares and upstream. (`PrintObject.cpp:4604–4629`)
