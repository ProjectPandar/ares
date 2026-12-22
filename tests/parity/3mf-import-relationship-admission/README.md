# 3MF import relationship-admission parity fixtures

All fixtures are derived from the approved control archive
`tests/parity/3mf-resource-vertex-defaults/control.3mf` (SHA-256
`adb38ee8df9485a864135007753fb935aedf7883fe37f910109f20145f3c7be2`) so Native
can slice every case. `manifest.json` records archive hashes; no Native slice
output is committed.

- `control.3mf`: unmodified production-extension root component targeting the
  overhang sub-model.
- `duplicate-rel-id.3mf`: root model relationships repeat the same `Id` for the
  overhang target; duplicate identities are tolerated.
- `orphan-model-rels.3mf`: archive carries `3D/Objects/ghost.model.rels` with no
  owning `.model`; orphan relationship parts are ignored.
- `rels-alternate-model-type.3mf`: root model relationship uses the Microsoft
  production URI `http://schemas.microsoft.com/3dmanufacturing/2015/02/3dmodel`.
- `package-rels-extra-submodel.3mf`: package `_rels/.rels` adds an extra
  `3dmodel` relationship to `extra.model`, and the root component resolves that
  `p:path` sub-model.
- `submodel-rels-ignored.3mf`: the overhang sub-model has its own `.rels`
  pointing at a duplicate-id model; sub-model `.rels` are never scanned.
