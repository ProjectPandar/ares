
## Page part (section 0 pictures, 1 Jan)
Ares `web/app/src/viewport/primeTowers.ts` draws the Prepare tower preview: corner origin and rotation, one slab per filament (`depth / n`, alpha 0.66), brim extrusion 0.2 mm in the first filament colour, depth writes/back-face culling like the transparent pass; it follows `enable_prime_tower` and edited overrides.
Compared with the original window for `tower0.3mf` and `tower30.3mf` (top view): placement/rotation, slab order and brim match; the original also shows the "partially outside the printable area" warning at 30° which the page does not yet surface; grid lines/transparency and exact pixels were not fully verified.
