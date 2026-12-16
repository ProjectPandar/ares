# Stored object layer profile inputs

Inputs are authored from the tracked `object-range-layer-height.3mf`.
Run `generate.py` from the repository root to reproduce each ZIP and its
provenance. All original ZIP members except `layer_config_ranges.xml` are
preserved; variants add only the authored `layer_heights_profile.txt`.
No Native G-code or historical output receipt is stored here.

The profile belongs to original ModelObject ordinal 1, not resource ID 2.
`bbs_3mf.cpp:2824-2883/2087-2090` imports it and
`PrintObject.cpp:3805-3833` selects it before `Slicing.cpp:807-866`.
The public validated slice must preserve the entire ordered Native stream.
The absent variant is an inactive control; ramp and step must change its
physical layer schedule. Runtime Native uses OrcaRunner slice_case caching.
`layer-ranges.3mf` keeps the base's `layer_config_ranges.xml` on the
two-plate layout; `modifier.3mf` adds a modifier volume to the clone and
`seam-painted.3mf` paints seam facets on it. All are sliced after a live
Native resave; the identical-pair layout is the absent control.
`transform-group-ranges.3mf` has three source objects sharing one mesh resource,
with 0.1 mm and 0.15 mm ranges on the first two source ordinals and two
transformed instances of the third source object at 0 degrees and 90 degrees.

## Tree support validation

`tree-support-dome.3mf` is an unsliced Native v2.5.0 export of a synthetic
6 mm overhanging dome with Bambu Lab X1 Carbon 0.4 nozzle, 0.20mm Standard
@BBL X1C, and Bambu PLA Basic. It enables `tree(auto)` support at a 45°
threshold with two top interface layers. The tests use the same mesh and
presets for all controls, set the support style, and generate the adaptive
variant through `PlaterSession` at quality 0.15 before saving it. The fixture
contains neither stored profile knots nor pre-sliced G-code.
