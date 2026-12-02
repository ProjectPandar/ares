# Klipper exclusion center and outline

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
computes `EXCLUDE_OBJECT_DEFINE CENTER` from the instance bounding box
(`GCode.cpp:11549–11553`, `Print.cpp:7124–7126`). The box merges all
transformed model-part mesh vertices in double precision
(`Model.cpp:1782–1794`, `TriangleMesh.cpp:456–462`). The center is
converted to plate coordinates and written using the stream's default
precision. The outline follows the quantized convex-hull path
(`Print.cpp:7128–7131`, `Model.cpp:2625–2644`).

In `project_slice/gcode_emit/footprint.rs`, collect center bounds from
fully transformed mesh vertices and retain the existing quantized hull
coordinates for `POLYGON`.

A K1 cantilever with the mesh rotated 90° about Z exposes the center
rounding difference. The level plate and 25° X tilt both report
`CENTER=101.75,123` in Native. X tilt moves the Organic support
extrusions through the lower-polygon shift in
`Support/TreeSupport.cpp:939–954`. Compare the entire output of both
angles through the public API and CLI.
