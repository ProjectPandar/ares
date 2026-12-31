
## Page part (section 0 pictures, 1 Jan)
Ares `web/app/src/viewport/primeTowers.ts` draws the Prepare tower preview: corner origin and rotation, one slab per filament (`depth / n`, alpha 0.66), brim extrusion 0.2 mm in the first filament colour, depth writes/back-face culling like the transparent pass; it follows `enable_prime_tower` and edited overrides.
Compared with the original window for `tower0.3mf` and `tower30.3mf` (top view): placement/rotation, slab order and brim match; at 30° both show the "Prime tower is partially outside the printable area, and it cannot be printed." message and a disabled Slice plate; the page draws slabs and brim as one mesh with material groups so each pixel blends once. Grid lines/transparency and exact pixels were not fully verified.
