# XML attribute defaults and colour groups: public slicing parity

Source boundary: OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Format/bbs_3mf.cpp:707-720,3787-3822,3931-3953,4142-4258,4023-4052`
and `src/libslic3r/Format/3mf.cpp:1776-1794`. Missing or empty XML attributes
take upstream defaults, metadata keeps the previous name, and triangle material
attributes are accepted/ignored while object colour-group `pid` mapping stays
intact.

Cases are copied from the measured probe suite: `control.3mf`,
`metadata-no-name.3mf`, `metadata-after-named-missing.3mf`,
`metadata-name-empty.3mf`, `colorgroup-no-id.3mf`,
`colorgroup-no-color-attr.3mf`, `object-id-missing.3mf`,
`object-type-empty.3mf`, `colorgroup-pid-extruder2.3mf`, and
`triangle-pid-material-attrs.3mf`. All case hashes are in `manifest.json`.
No Native output is committed.

The test runs fresh Native `--slice 0 --outputdir` on every case and the repeat
leg, requires complete Native output and normalized repeat neutrality, then
runs validated Ares API and real bare CLI and requires raw API/CLI equality plus
complete generator-only byte equality with Native. No expected-refusal or
relaxed-comparator path is present.
