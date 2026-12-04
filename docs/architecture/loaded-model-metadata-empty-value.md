# Missing values on loaded 3MF names and modules

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads a missing XML string attribute as empty (`src/libslic3r/Format/bbs_3mf.cpp:538–542`). For object and part `<metadata>`, the reader uses that getter for `key` and `value` and appends nonempty-key records in document order (`:4576–4583,4609–4624`).

When loading `Metadata/model_settings.config`, treat a missing `value` on object `name` and `module` or part `name` as `value=""`. The existing ordered assignment handles the resulting empty string like an explicitly empty attribute. A trailing record clears an earlier value. The object loop assigns `name` and `module` at `bbs_3mf.cpp:2272–2279`; the volume loop assigns `name` at `:5425–5428`. An empty part name inherits the object name at `:5478–5485`. The writer omits an empty object module and emits the resolved part name at `:8319–8321,8350–8352`.

Keep existing key requirements and plate behavior. A missing value on a generic configuration key is not part of this change. Those keys can enter `set_deserialize("")` in Orca, which has not been verified here. This change does not alter admitted geometry or the existing name fallback.

## Verification

Use the synthetic one-part K1 project. Only `Metadata/model_settings.config` varies. Run each row as a separate public CLI parity test in both pinned Native lanes with `--slice 1 --export-3mf`. The saved object remains `Probe`. Verify its module, saved part name and the ordered motion against Native.

| Input | Saved module | Saved part name |
|---|---|---|
| `module=DraftModule`, then `module` with no value | Absent | `Part 1` |
| Sole part `name` with no value | Absent | `Probe` |
| Part `name=Part 1`, then `name` with no value | Absent | `Probe` |
| `module=DraftModule`, then `module` with an explicit empty value | Absent | `Part 1` |
| Sole part `name` with an explicit empty value | Absent | `Probe` |
| Part `name=Part 1`, then `name` with an explicit empty value | Absent | `Probe` |
| Unchanged project | Absent | `Part 1` |
