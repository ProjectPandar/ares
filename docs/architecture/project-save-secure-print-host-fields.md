# Secure print-host fields in saved 3MF projects

## Upstream contract

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/PresetBundle.cpp:5470–5482`, builds `full_config_secure`
from `full_fff_config(false, filament_maps)` and erases exactly these keys:

- `print_host`
- `print_host_webui`
- `printhost_apikey`
- `printhost_cafile`
- `printhost_user`
- `printhost_password`
- `printhost_port`

The normal plater 3MF export passes that config to the archive writer
(`src/slic3r/GUI/Plater.cpp:20493`, `src/libslic3r/Format/bbs_3mf.cpp:8199–8204`).
`printhost_authorization_type` and `printhost_ssl_ignore_revoke` are not erased.
An ordinary save retains their values, including the default `key` and `0`.

## Rust boundary

`crates/ares-core/src/project/export/scene.rs` calls
`project_settings::write_secure` for the plater save and the public
`export_project_3mf` entry. Replace the prefix-based erasure in that writer
with the seven explicit keys. This changes only what is erased from the
composed configuration. It neither fills missing settings nor changes the
connection-field handling for the distinct CLI/sliced serialization paths.
Published-project behavior and preset refresh are outside this slice.

## Acceptance

Open an ordinary FFF 3MF against a pinned synthetic catalog and save it.
Compare the complete raw `Metadata/project_settings.config` member with the
Native `full_config_secure` serialization used by the upstream archive writer.
Use the pinned Native preset-selection observer before Ares in each lane.
Exercise both default flags and explicitly configured flags, with synthetic
values in all seven excluded fields. Verify the Native preset has those values
before saving and neither export writes the excluded fields. Compare the rest
byte for byte without dropping the two retained flags or any other fields.
