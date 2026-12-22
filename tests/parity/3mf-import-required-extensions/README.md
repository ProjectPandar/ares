# Required extensions: public slicing parity

Source boundary: OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Format/bbs_3mf.cpp:3729-3736` and
`src/libslic3r/Format/3mf.cpp:1606-1612`: `_handle_start_model` reads only
`unit`; `requiredextensions` is writer-only (`bbs_3mf.cpp:7198`).

`control.3mf` is the approved slicing control from
`tests/parity/3mf-resource-vertex-defaults/control.3mf`, SHA-256
`adb38ee8df9485a864135007753fb935aedf7883fe37f910109f20145f3c7be2`, with
`requiredextensions="p"`. `positive.3mf` changes only root model attributes to
declare `xmlns:m` and `xmlns:x` and set
`requiredextensions="p m x q"` (production, material, unknown declared, and
unknown undeclared tokens). `positive-only.3mf` changes only root model
attributes to declare `xmlns:x` and set `requiredextensions="x q"` (unknown
declared and undeclared, no production/material token). Every other ZIP entry
is byte-identical; hashes are in `manifest.json`. No Native output is committed.

The test runs fresh Native `--slice 0 --outputdir` on control, both positives,
and a repeat, requires complete Native output and repeat neutrality, then runs
validated Ares API and real bare CLI and requires raw API/CLI equality plus
complete generator-only byte equality with Native. No expected-error or relaxed
comparator path exists. Current Ares must fail positive admission on
unsupported required extension; the fix must make all legs strictly equal.
