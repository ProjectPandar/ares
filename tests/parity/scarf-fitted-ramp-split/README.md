# Fitting-aware scarf split fixtures

The fixed and adaptive inputs use the same synthetic overhanging dome, Bambu
Lab X1 Carbon 0.4 mm, 0.20 mm Standard, Bambu PLA Basic, and Classic walls.
External scarf ramps are unconditional (10 mm, ten steps, 10% start height,
10% seam gap). The fixed project has no layer profile. The adaptive project
adds `Metadata/layer_heights_profile.txt`, generated at quality 0.15 with the
Ares `PlaterSession` layer-height edit/save workflow.

The linear control changes only `enable_arc_fitting` to `disabled` from the
fixed project. The ordinary-arc control changes only `seam_slope_type` to `none`.

The CLI tests check the Native cap's ramp and arc activity, then compare the
entire generated G-code, including progress records. Only the canonical
generator banner is normalized. Native OrcaSlicer v2.5.0 output is produced at
runtime; no G-code golden is stored here.
