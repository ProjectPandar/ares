# Variable layer height brush width

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` owns the width in
`GLCanvas3D::LayersEditing` (`GLCanvas3D.hpp:303,658`). The width starts at `2.0f` mm. Closing
and reopening the editor toggles whether the canvas uses the editor and preserves the width
(`GLCanvas3D.cpp:482–490,2325–2329`, `GLCanvas3D.hpp:329`). The selected-object thickness bar
consumes vertical wheel rotation when layer editing is enabled (`GLCanvas3D.cpp:4561–4575`).

The Prepare viewport holds the width for the lifetime of the canvas. The editor starts each
mount with that value. It shares the updated width with the thickness strip, model hover
band, and subsequent brush stamps (`GLCanvas3D.cpp:588–589,742–743,782`). The wheel modifies
this display and input value without storing a profile, invalidating a slice, or taking an
undo snapshot.

Browser `WheelEvent` reports a signed `deltaY` in pixels, lines, or pages. Use the existing web
units of 100 pixels, 3 lines, or 1 page per step. Browser input provides these units rather than a
standard physical wheel notch. Preserve fractional steps, reverse the sign for positive browser
scroll to narrow the edit area, and compute `width * (1 + 0.1 * rotation / step)` using float32
arithmetic in the native evaluation order. Clamp to `1.5–10` mm. Consume a finite, nonzero
vertical wheel event only over the bar with a current editor view. Horizontal-only motion and
browser pinch gestures (represented as Ctrl+wheel) keep their browser event behavior.

## Verification

Use the public browser editor on the synthetic dome. Assert fractional and whole-step changes
in the displayed width with pixel, line, and page input. Verify both limits, the reversed
direction, and the width after closing and reopening. Verify horizontal-only and pinch wheel
input leave the width unchanged and are not prevented by the brush. Save the project after
wheel-only edits and check the profile member is still absent. Keep the existing browser stroke
workflow and profile replay as integration coverage for the manual editing path.
