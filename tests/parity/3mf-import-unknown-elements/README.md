# Unknown model elements: public slicing parity

Source boundary: OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Format/bbs_3mf.cpp:256-271,3556-3645` and
`src/libslic3r/Format/3mf.cpp:1483-1560`. The loaders match literal tag names
with `strcmp`; tags outside the recognized vocabulary are ignored.

`control.3mf` is the approved slicing control from
`tests/parity/3mf-resource-vertex-defaults/control.3mf`, SHA-256
`adb38ee8df9485a864135007753fb935aedf7883fe37f910109f20145f3c7be2`.
`positive.3mf` adds only unknown resources elements in `3D/3dmodel.model`
(and the `xmlns:m` binding on the root): core-namespace `basematerials`,
material `texture2dgroup`/`tex2coord` and `texture2d`, a vendor widget, a
production widget, and a core-namespace `colorgroup`/`color`. Every other
ZIP entry is byte-identical; complete entry hashes are in `manifest.json`.
No Native output is committed.

The test runs fresh Native `--slice 0 --outputdir` on control, positive,
and a positive repeat, requires complete Native output and normalized
neutrality, then runs validated Ares API and real bare CLI and requires
raw API/CLI equality plus complete generator-only byte equality with
Native. No `is_err`, expected-refusal, skip, or relaxed-comparator path is
present. The current pre-fix Ares must fail on positive admission; the fix
must make all three legs strictly equal.
