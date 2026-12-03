# Automatic inner brim ear offsets

OrcaSlicer 2.5.0 constructs automatic inner ears from the reversed first-layer holes. The offset at line 598 defines the region subtracted from the ear discs. The offset at line 603 supplies the contour whose concave corners place the discs. Both calls use the default `offset_ex` join `jtMiter` and miter limit `3`. See [`Brim.cpp` lines 596–606](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Brim.cpp#L596-L606) and [`ClipperUtils.hpp` lines 31–39](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/ClipperUtils.hpp#L31-L39).

In `crates/ares-core/src/brims/ears.rs`, replace the rounded offsets in the inner-hole branch of `area` with the upstream miter join and limit. The port covers the `-(width + gap)` inset and the `-gap` contour passed to `make_auto`.

Verify through the public slicing API and CLI against OrcaSlicer using a stock Ender-3 project with an L-shaped through-hole. With a 0.8 mm brim gap, zero detection length, and a 125° maximum angle, Native emits an inner ear at the concave corner. The zero-gap and outer-only controls pin behavior on the same mesh. Compare the entire G-code in Official and Seeded with the existing generator-line normalization.
