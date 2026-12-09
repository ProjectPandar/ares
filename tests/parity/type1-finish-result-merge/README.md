# Type1 finish-result merge projects

[`../bbl-type1-tower/two-categories.3mf`](../bbl-type1-tower/two-categories.3mf)
is the unchanged traditional timelapse control: two synthetic 10 mm cubes
with stock X1 Carbon 0.4 mm, Bambu PLA Basic, and Bambu Support For PLA/PETG.

- `smooth.3mf` changes only `timelapse_type` from `0` (traditional) to `1`
  (smooth) in `Metadata/project_settings.config`.
- `smooth-with-finish.3mf` also scales both cubes to 0.6 mm in Z and puts
  their bottoms back on the bed, using the build-item transforms in
  `3D/3dmodel.model`. The shorter project includes a smooth layer where
  the finish result has brim extrusion after the toolchange.

The tests compare the complete ordered G-code from live Native, the
Ares API, and the Ares CLI. Only the generator banner is normalized.
