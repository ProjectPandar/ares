# Layer thickness at the cursor

Match `GLCanvas3D::LayersEditing::get_tooltip` in OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, `src/slic3r/GUI/GLCanvas3D.cpp:541–564`).
Show the layer thickness at the cursor to three decimal places while the pointer is over the thickness
bar. Use the same cursor Z and effective profile as the Web brush preview in `LayerHeightBrush.tsx`.
Show the current draft result as soon as the edited profile arrives and hide the readout on leave.

Scan adjacent profile knots from the top down. Use the last interval containing the cursor Z,
including either endpoint. Interpolate the two thicknesses by their Z positions. When an interval has
zero width, use its later thickness. The reverse scan ensures that a repeated-Z step shows its upper
side at the exact boundary. Use float32 knot positions and interpolation fraction as in the native
code. Display a value only for a positive thickness. The readout is a view of the profile, alongside
the separate brush width control. Adaptive generation and Quality / Speed are separate slices.

## Verification

Import a synthetic profile with a repeated-Z step and a linear ramp. Check the visible thickness
below and at the step, inside the ramp, during a brush draft, and after cancelling it. Move off the
bar and verify that the readout disappears. Keep the saved project after cancellation to verify that
it still contains the original profile.
