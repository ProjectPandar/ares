# Belt brim with support on a tilted floor

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) uses `Print::has_tilted_belt` to require X or Y rotation and an absolute tilt of 1° through 85° inclusive (`src/libslic3r/Print.cpp:857–867`, `BeltBrim.hpp:49–50`). `BeltBrim.cpp:438–448` initializes the floor context and takes the frame from its axis and shear. Its obstacle collection clips brim paths against the current object's installed support fills during layer bands and the prologue (`BeltBrim.cpp:403–435,561–595`).

Apply the tilted-floor condition in `crates/ares-core/src/project_slice/belt/brim/mod.rs::admits_support_brim` for automatic Grid, Snug, Tree Default, and TreeSlim. Reuse the absolute tilt range in `enabled` and require an X or Y axis. Retain the existing style, placement, owner, filament, purge, outer-brim, and enforced-layer requirements.

Exercise two placements with a 4 mm outer brim and support in five cases. Use Grid at X/+35°, Grid and Snug at Y/+45°, and plate-only Tree Default and TreeSlim at Y/+30°. Each case must show printed Native support and brim, with brim extrusion differing from the same project with support disabled. Compare complete ordered Native, CLI, and public Rust API G-code in Official and Seeded after removing only the generator banner. Compare the support-only and brim-only controls using the same normalization.
