# Hub device data feeds the ported AMS filament sync

The AMS sync itself is already ours: `PresetBundle::sync_ams_list` (`PresetBundle.cpp:4569-5085`)
is ported in `crates/ares-core/src/profiles/ams_sync/` and reachable from the browser as
`catalog.syncAmsList(request)` (`crates/ares-wasm/src/profiles/catalog/methods.rs:76`). What is
missing is the step before it: upstream builds that request from a connected device, and we have
no device at all. This change adds the device-to-request mapping, a decoder for the printer JSON a
Pandar Hub serves, and a command-line flag that syncs from such a file before slicing. The browser
wiring follows separately and consumes the same core entry.

`docs/architecture/ams-filament-sync.md` stays the owner of the sync semantics; its Deferred
section lists the device tray builder this change now picks up. `docs/architecture/web-pandar-print-host.md`
is the precedent for treating Hub data as ordinary input rather than an exception.

## Upstream owner

`Sidebar::build_filament_ams_list` (`Plater.cpp:6097-6165`) turns one device into the request map.

- Pull-mode agents refresh first (`:6102-6108`); without a device it returns an empty map (`:6100`).
- `build_tray_config` (`:6110-6134`) writes one `DynamicPrintConfig` per tray with the keys
  `filament_id`, `tag_uid`, `ams_id`, `slot_id`, `filament_type`, `tray_name`, `filament_colour`,
  `filament_multi_colour`, `filament_colour_type`, `filament_exist`, `filament_slot_placeholder`
  and `filament_is_support` (`:6114-6131`).
- `filament_is_support` is not device data: it comes from `get_filament_by_filament_id` on the
  bundle (`:6126-6129`).
- Virtual trays come first when the device supports them (`:6136-6142`): the first external slot
  takes `0x10000 + id`, every later one `0 + id`, and the name is the literal `Ext` (`:6139`).
- AMS slots are keyed `extruder + (ams_id * 4 + slot_id)` (`:6162`), where `extruder` is
  `GetExtruderId() ? 0 : 0x10000` — the main extruder is the right one and carries the bit
  (`:6159`).
- `get_ams_name` (`:6144-6154`) names a slot `A1`-`Z4` for ids 0-25 and `HT-A`-`HT-Y` for 128-152.
- The tray's `setting_id` is the device's `tray_info_idx` (`DeviceManager.cpp:4212`, `:4238`,
  `:5177`). This matters for the mapping below, because the Hub exposes two similar fields.

`Sidebar::sync_ams_list` (`Plater.cpp:6309-6545`) is the GUI entry around it. Its guards are
device-session guards: no device (`:6314-6315`), an empty tray list split by connection state
(`:6319-6330`), "no filament at all" measured as every tray having an empty `filament_type` and a
false `filament_exist` (`:6333-6348`), and a refusal when the connected and selected printers
differ (`:6350-6351`). The mode comes from two application-config reads, append-colour and
colour-only (`:6407-6409`), and everything after is dialogs, badges and project actions.

## What this change adds

1. **A pure device builder** in `profiles/ams_sync/`: device units and external slots in, the
   existing `BTreeMap<i32, AmsTray>` out, with the key arithmetic and `Ext`/`A1`/`HT-A` naming of
   `:6136-6165`. No I/O, no network, no device types from any vendor SDK. `filament_is_support`
   resolves through the catalog, as upstream resolves it through the bundle.
2. **A Hub decoder** in its own module: the printer JSON a Hub serves in, the builder's device
   input out. Serde only; unknown fields ignored; no HTTP.
3. **One entry** on the catalog handle: JSON bytes in, decode, build, then the existing
   `sync_ams_list` with the caller's mode and state. No sync semantics are re-implemented.
4. **A WASM method** beside `syncAmsList`, so the browser fetches from the Hub, passes the JSON
   through and applies the result.
5. **A command-line flag** that reads such a file and syncs the loaded filament list before
   slicing.

## The Hub's input

The contract is `contracts/hub-client.openapi.json` in the Pandar Hub repository (read-only; it is
not vendored here). `GET /api/v1/tenants/{tenant_id}/printers/{printer_id}` returns `Printer`,
whose `materials` is `PrinterMaterials`:

- `ams_units[]` — `unit_id`, `unit_kind`, `toolhead`, `trays[]`
- `external_spools[]` — the same tray fields plus `external_id`
- `active_tray`, `filament_switch_installed`, `observed_at`

A tray carries `tray_id`, `type`, `color`, `multi_color`, `filament_id`, `setting_id`, `name`,
`remaining_estimate`, `k_value`, `toolhead`, `global_tray_id` and `exists`.

`toolhead` is a free-form string in the contract, but the Hub only ever writes `R`, `L`, `LR` or
null: `normalize_toolhead` maps the device's nozzle bits to `R`/`L`, and to `LR` only for an
installed filament switch, while `default_dual_ams_toolhead` falls back to unit `0` being `R` and
unit `1` being `L` on a dual-nozzle machine with exactly two units (`crates/pandar-agent/src/machine/materials.rs:280-293`,
`:347-372` in that repository).

## Mapping

| Upstream key (`:6114-6131`) | Upstream source | Hub field | Note |
|---|---|---|---|
| `filament_id` | `tray.setting_id` | `tray.filament_id` | Upstream's `tray.setting_id` is the device's `tray_info_idx` (`DeviceManager.cpp:4212`, `:4238`, `:5177`), and that is the field the Hub publishes as `filament_id` (`crates/pandar-agent/src/machine/materials.rs:186-195` there, preferring `tray_info_idx` and deriving the other id when one is missing). The Hub's `setting_id` is the `GFSL…` form of the same id (`materials/identifiers.rs:5-20`). Taking the same-named field would break preset matching. |
| `tag_uid` | `tray.tag_uid` | not served | Empty string. No sync path reads it. |
| `ams_id` | map key | `ams_units[].unit_id` | |
| `slot_id` | tray key | `tray.tray_id` | |
| `filament_type` | `tray.m_fila_type` | `tray.type` | |
| `tray_name` | `get_ams_name` (`:6144-6154`) | computed, **not** `tray.name` | |
| `filament_colour` | `wxColour` spelling (`:6120`) | `tray.color` | See the colour section. |
| `filament_multi_colour` | same, per entry (`:6130-6132`) | `tray.multi_color` | Order kept. |
| `filament_colour_type` | `to_string(tray.ctype)` | not served | Defaults to `0`. |
| `filament_exist` | `tray.is_exists` | `tray.exists` | Null is false. |
| `filament_slot_placeholder` | `tray.is_slot_placeholder` | not served | False. |
| `filament_is_support` | bundle lookup (`:6126-6129`) | not served | Catalog lookup by `filament_id`. |
| key | `extruder + ams_id*4 + slot_id` (`:6162`) | `toolhead` | `R` sets `0x10000`, `L` clears it, matching `GetExtruderId() ? 0 : 0x10000` (`:6159`). |

External slots do not follow that arithmetic. Upstream keys them `extruder + stoi(vt_tray.id)` with the
name `Ext` and the slot id as the literal string `0` (`:6136-6142`, the call at `:6139`), so their
`ams_id` is the device's own virtual-tray id — 254 or 255 — and never a `0`-based unit number.

| External field | Hub source | Note |
|---|---|---|
| `ams_id` | `external_spools[].external_id` | `normalize_external_id` in the Hub agent yields exactly `254`/`255`: from `toolhead` when present, else an `external_id`/`id` that already is `254`/`255`, else `255` for the first of a dual pair and `254` otherwise (`crates/pandar-agent/src/machine/materials/external.rs:118-146` there). |
| `slot_id` | upstream's literal `0` | The Hub's external `tray_id` is `0` for a single spool and the index for a dual pair (`materials/external.rs:76-87`); upstream always passes `0`, so that field is not used. |
| `tray_name` | upstream's literal `Ext` | `:6139`. |

`filament_colour_type` is not cosmetic here: our sync writes it into the project's slot arrays
(`profiles/ams_sync/mixed.rs:34`, `:63`, `mapped.rs:56`), so the default is observable in the
result and the comparison below pins it. The Hub serves no colour type today, so every synced slot
gets upstream's `ctype == 0` spelling until it does.

## Colour spelling

Upstream builds both colour keys through wx: `into_u8(wxColour("#" + tray.color).GetAsString(wxC2S_HTML_SYNTAX))`
for `filament_colour` (`:6120`) and the same expression per entry for `filament_multi_colour`
(`:6130-6132`). The documented behaviour of that flag is `#rrggbb` syntax (`wx/colour.h:25` in the
build's wx), with the alpha form when the colour is not opaque.

This spec deliberately does not assert the exact spelling — case, or whether a non-opaque colour
grows two more digits. The pinned tree does not vendor wx: `deps/wxWidgets` holds only
`wxWidgets.cmake`, which fetches `Orca-deps-wxWidgets` at `b44c39c100975a0ac0e46f937aa3f3eae5e18631`
(`:34-35`), and the reference is a prebuilt binary. Asserting a spelling from memory is exactly the
kind of hand-picked expectation this comparison is meant to exclude.

Instead the spelling is pinned at runtime. The oracle's AMS action receives an already-built tray
map (`ams_tray_config`, `tools/chain-probe/preset-select-ams.hpp:87`), so `build_tray_config`'s
normalisation is not exercised by it as it stands. The action gains a colour witness: for each
input colour string in the fixture it applies the same wx expression upstream applies and emits the
result. Our normalisation is compared against that witness, so a different case or alpha form fails
the test rather than silently agreeing with a wrong spec.

Colour fixtures: an opaque colour, a non-opaque colour, a lowercase input, and a multi-colour tray.

## Decisions this spec takes

These three are Hub-input rules with no upstream counterpart, and are stated as such.

1. **`toolhead == "LR"`** has no upstream counterpart: a tray belongs to exactly one key there.
   Such a tray is mapped to the main extruder (`0x10000`), where a single-extruder machine's trays
   also land. Refusing the sync instead would make a filament-switch printer unsyncable.
2. **`toolhead == null` with more than one unit** is refused with a named error rather than
   guessed, because guessing silently puts filaments on the wrong extruder. A single unit or an
   external-only device with no `toolhead` is treated as the main extruder.
3. **No colour type** maps to `0` rather than blocking the sync.

## Deferred, named

- Fetching from a Hub inside the command line. The flag takes a file; the network stays in the
  browser.
- `Sidebar::sync_extruder_list` (`Plater.cpp:6169` onward): nozzle, flow, AMS count and the H2C
  handling. No nozzle or machine changes, no automatic remapping.
- The dialog-bound parts of `sync_ams_list`: the mapping dialog (`:6359-6385`), the printer-identity
  refusal (`:6350-6351`), connection-state messages (`:6319-6330`), badges, application-config
  writes, `on_filament_count_change` (`:6439-6443`) and flush recalculation (`:6449-6464`), all
  already deferred by the sync spec.
- Mapped and colour-only entry modes (`:6407-6409`). This change syncs in the overwrite mode the
  existing request already models; the other two need the dialog's user mapping or a further flag.
- Per-tray humidity, dryness, `k_value`, `remaining_estimate` and `active_tray`: upstream's request
  carries none of them.
- A real `filament_colour_type`, `tag_uid` and slot-placeholder flag, until the Hub serves them.

## The flag

`--load-hub-ams <FILE>` joins the `--load-settings` / `--load-filaments` family.

- It takes exactly one path to a Hub printer JSON file, the response body described above. A
  `materials` object on its own is also accepted, so a caller can pass the smaller document.
- **Valid only with a single 3MF project input.** The sync replaces that project's filament list,
  and both the request and the result are expressed in the project's own slots. An STL input, a
  mixed input list or more than one model with this flag is `CLI_INVALID_PARAMS` (-2) with a
  message naming the flag; it is not silently ignored.
- It conflicts with `--load-filaments`: both decide the filament list, and upstream has no flag
  that merges them. It also conflicts with `--load-filament-ids`, which is an assembly-path flag
  assigning one filament per input model, bounded by the `--load-filaments` count
  (`assembly.rs:82-95`) and already refused together with a 3MF input (`:77-81`) — the input this
  flag exists for.
- It composes with `--load-settings` and `--uptodate`, which decide the printer and process the
  sync then syncs against.
- Argument order does not matter; the sync runs after the project and its presets are admitted and
  before slicing, so the sliced G-code reflects the synced list.
- Exit codes follow upstream's table (`Utils.hpp:42-58`): a missing file is `CLI_FILE_NOTFOUND`
  (-3), a document that cannot be parsed or decoded is `CLI_CONFIG_FILE_ERROR` (-5), and a device
  that cannot be synced — no trays, or the refusal in decision 2 — is `CLI_INVALID_PARAMS` (-2).
  Each writes the usual `result.json` with that `return_code` and a message naming the flag.
- On success `result.json` is unchanged in shape. The synced list is observable in the sliced
  G-code's config block, which is what the comparison uses; no new field is added to the result.

## How it is proved

Every expected value comes from Native at runtime. Nothing in the comparison is a preset, colour or
slot order chosen by hand.

**1. Whole G-code, ours against the reference, same trays.** Three legs:

- *The oracle leg.* The AMS action already runs the real `PresetBundle::sync_ams_list`
  (`tools/chain-probe/preset-select-ams.hpp:192`) and emits the post-sync state: the selected
  filament preset names and the project vectors `filament_colour`, `filament_multi_colour`,
  `filament_colour_type`, the three maps and the flush vectors (`capture_ams_state`, `:66-85`, keys
  listed at `:33-38`). The fixture trays go in; that state comes out.
- *The reference leg.* The same fixture project is sliced by the reference with that emitted state
  applied: the preset names through `--load-filaments`, the vectors as command-line overrides
  (`--filament-colour`, `--filament-multi-colour`, `--filament-colour-type` and the maps when the
  sync changed them). Upstream applies command-line overrides after loading the preset baseline
  (`OrcaSlicer.cpp:4138-4226`), and this harness already builds exactly that argv from a config map
  (`crates/ares-cli/tests/orca_parity/runner/native_user_presets.rs:144-150`).
- *Our leg.* The same project sliced with `--load-hub-ams <hub.json>`.

The comparison is the whole G-code, as the other parity cases do, so a wrong colour, type, slot
order or map fails. The Hub fixture covers the mapping table: two units on both toolheads, an
external spool keyed 254/255, a multi-colour tray, an absent tray, and an unknown filament id.

**2. The sync result itself against the oracle.** The same tray fixture goes through the AMS action
and the emitted mapping, warnings, merge hints, extruder tray keys and slot arrays are compared
with ours. This is what pins the `filament_colour_type` default, the `0x10000` key groups
(`profiles/ams_sync/mod.rs:107`) and the external 254/255 keys, and it is where the colour witness
above is compared.

**3. The decoder and builder through the public API**, one case per failure row.

Failure rows, each an expected outcome rather than a crash: a file that is not JSON; a printer with
no `materials`; `ams_units` and `external_spools` both empty; every tray absent or typeless, which
is upstream's "no filament" condition (`:6333-6348`); an unknown `filament_id`, which the sync
already reports as a warning category; a multi-colour tray; a dual-toolhead device, which must
produce both key groups; a null `toolhead` on a multi-unit device, refused per decision 2; more
trays than the project has slots, which the sync's own append and merge hints already cover; and
the flag with an STL input, which is the admission refusal above.

### Oracles and environment

No new oracle. The AMS action is the `preset-select` variant, built by CI
(`.github/workflows/oracles-build.yml:90`) and restored into the environment as
`ARES_ORCA_PRESET_SELECT_BIN` (`scripts/ci/restore-oracles.sh:183`), which the existing AMS
comparison already uses (`crates/ares-cli/tests/project_preset_selection/ams_sync.rs:50`); the
colour witness is a new field in that same action, needing a rebuild of that variant but no new
binary. The reference slice leg uses the parity reference the other cases use. A missing key is not
a silent pass: with `ARES_REQUIRE_ORCA=1` the lookup panics, and otherwise it prints a SKIPPED line
naming what was not executed (`tests/support/native_environment.rs:4-31`).

## Web entry

On the signed-in Devices tab, the Bambu printer card offers **Sync AMS**. The action reads
that printer's current details from the tenant endpoint, not the list or live status snapshot.
It sends the response JSON and the active printer, process, installed presets and slot state
through `PresetCatalog.syncHubAmsList` on the catalog worker. Rust owns decoding, tray guards,
and overwrite sync; TypeScript does not interpret materials or match presets.

As with Native's direct sync (`Plater.cpp:6407-6443`), the returned slot list replaces the
active list. The web app uses its regular preset state and persistence, and invalidates old
slice results. If the session or active project changes while a sync is in flight, its result
is discarded. The action requires a printer and process to be selected and slicing to be idle.
Sync into a plater session with its own edited filament slots is deferred: applying only the
preset selection would leave those edits in control. Printer identity matching, map and
colour-only dialogs, nozzle changes and GUI-only follow-up actions remain deferred.

Playwright uses the pinned `preset-select` observer to run overwrite on the same trays. The
worker case compares the returned slot list, palette and tray order. The signed-in case starts
from a P1S selection with one filament, syncs a detail response with two trays, and checks the
ordered preset names and swatches in Prepare against the observer's result, not a status count.

## Witness

Before the code lands, the command-line case fails with our current binary because the flag does
not exist, and the oracle case fails because nothing builds a request from device data. After it,
both pass against the reference on the same trays.
