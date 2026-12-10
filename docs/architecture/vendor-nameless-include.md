# Nameless vendor include templates

## Upstream behavior and user reach

No stock vendor in OrcaSlicer v2.5.0 contains this input. Users encounter it through third-party vendor packs. A missing or empty child name paired with missing or empty `instantiation` can currently prevent an Ares CLI slice using presets from the pack.

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads the row name and relative path from the vendor index (`src/libslic3r/PresetBundle.cpp:8197–8217`). After decoding a listed child, `PresetBundle::parse_vendor_json` uses the manifest row name and sets `instantiation` to `"false"` when both decoded fields are absent or empty (`:8421–8454`). The same parser reads process, filament and machine children (`:8511–8533`). Both installed vendor loading and explicit CLI source resolution call this reader (`:654–688,3416–3424,8124–8128`).

The resolver records the template’s configuration diff from its collection default, registers it by the resolved name, and leaves it config-only for an ordinary vendor. A later preset layers the diff over its parent before applying its own options (`PresetBundle.cpp:7829–7847,7856–7860,7963–7971,8036–8095`).

## Ares boundary

Share the manifest row binding in `crates/ares-core/src/profiles/catalog/document/child.rs` across explicit CLI preset sources, installed resource manifests, and incremental and one-shot vendor catalog envelopes. Bind the child under the manifest row name before requiring a name, binding source identity, or registering includes. Each input keeps its existing metadata decoding and `instantiation="false"` installation rules. Non-string metadata and other malformed children still use the caller’s existing error path. User presets, standalone CLI presets, and imports do not supply a vendor row. The adjacent named `gcode` rule and vendor `Template` selectability are outside this slice.

## Verification

Run Native first in the official and seeded lanes. Use a synthetic include template listed ahead of its includer in a staged Creality pack. Give its file stem a different value from its manifest row name so the witness requires the row binding. Keep the selected machine, process, filament, and model fixed. Cover both omitted fields and both empty strings. Use a named template with `instantiation="false"` as the positive control, and remove only the includer’s `include` for the control without an overlay.

Compare exit status and complete G-code and `result.json` with the existing generator-banner and wall-clock normalization. The two witnesses must produce the same Native outputs as the named control within each lane, and both controls must match across engines. The named control yields a 0.21 mm layer height, while removing the include yields 0.20 mm. Verify the same layer-height resolution and malformed-child rejection through the installed resource, incremental catalog, and one-shot catalog APIs.
