# Planar Cut with ordered connectors on a tilted frame

Ares base: `27b347ffff814dc3cf08a4df25f4f7bb2bd593e7`.
OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream rule

`src/libslic3r/CutUtils.cpp:316–367` (`Cut::perform_with_plane`) walks source
volumes in encounter order. Each unprocessed connector volume is dispatched
to `process_connector_cut` with the same cut matrix. There is no check on
list length, connector-kind combination, or repetition. At `:100–166`,
`process_connector_cut` dispatches by the individual connector's type:

- Plug and Snap leave an upper negative hole and a lower model part. Snap
  uses a cylindrical upper hole and retains its one-sided Snap mesh below.
- Dowel leaves a negative clip on each half and creates an upright nominal pin.
  The halves precede detached pins, which are appended in Dowel encounter
  order (`:399–409`).

`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3479–3499,4092–4123` is the input-producer
reference: the GUI aligns each connector to the common frame, doubles
prismatic Dowel height, offsets one-sided connectors by half their depth,
then authors one negative source volume per connector with its own kind,
ordinal and tolerances. The GUI and collision checks are not ported here.

## Admission and Ares destination

Port the upstream per-entry dispatch rule for a proper **non-horizontal**
frame. For one supported solid and instance, the existing
`PlaterSession.cut(object, instance, frame, { connectors })` accepts a nonempty
ordered list of any already-supported connector entries: round prismatic
Plugs, square prismatic Dowels, and default round Snaps. A Dowel is optional;
none of these kinds is required. There is no list-level kind, multiplicity,
length, or permutation restriction in this scope, so repeated Snaps and
lists containing all three kinds use the same dispatch.

The current gate in `crates/ares-core/src/plater/cut/one_sided.rs:93–104`
rejects any multi-entry framed list containing a Snap except exactly one
Plug and one Snap on a tilted frame. Replace the tilted pair exception with
per-entry admission for the tilted list. Do not change the existing
non-horizontal classification (a frame normal with a nonzero bed-XY
component), the proper orthonormal-frame check, or the remaining input
validation. In particular, dimensions and tolerances must satisfy the current
per-kind checks; every XYZ center must be finite and within `1e-9 mm` signed
distance of the plane. The list stays mutually exclusive with dedicated
connector fields, keep flags, explicit placement and `keepAsParts`. A rejected
request must leave the scene unmodified.

The frame-scoped form with a horizontal normal, including the identity frame,
retains its existing admission, including rejection of a multi-entry list
containing a Snap. Numeric-Z APIs and their existing connector forms are
unchanged. This supersedes only the tilted kind/length and tilted multi-Snap
restrictions in [the tilted Plug/Snap slice](2026-12-06-planar-cut-tilted-mixed-plug-snap.md).

Reuse the ordered XYZ decoder in
`crates/ares-wasm/src/plater/transform/cut.rs:69–97` and the existing
`CutOrientedConnector` dispatch in
`crates/ares-core/src/project/domain/cut/oriented.rs:39–69`. Do not change the
public transport, per-kind mesh builders, cut-frame application, default
placement, or atomic scene installation. Keep both halves and any detached
pins. For `N` entries, each half contains its solid plus `N` connector volumes
in input order; each Dowel adds one single-volume object after the halves.
Keep the existing complete-family format and recognition in
`crates/ares-core/src/project/cut_information.rs:110–178`: the halves have the
same ordered bindings at volume ordinals `1..N`; each Dowel pin has its own
binding at volume ordinal `0`. Preserve order, each entry's kind and
tolerances, and one family identity across save, reopen and resave.

Deferred: other connector shapes or styles, nondefault Snap proportions,
local spin, GUI authoring and collision checks, alternate placement/keep
modes, multiple solids or instances, recutting, and slicing the overlapping
family as a single print. No new archive format or separate oriented API.

## Native witnesses and public checks

Use `tests/parity/planar-cut/cut-frustum.3mf`, plane center `[135.5, 136, 5]`,
and +12° rotation about bed Y. A center at bed XY `(x, y)` is
`[x, y, 5 - (x - 135.5) × tan(12°)]`. The two three-kind witnesses use the same
centers and dimensions, changing only the list order:

| Kind | Bed XYZ center | Radius / depth | Radius / height tolerance |
|---|---|---|---|
| Plug | `[136.75, 135, 4.734304297912472]` | `1.5 / 1.5` | `0.25 / 0.5` |
| Snap | `[133.75, 138, 5.371973982922539]` | `1.5 / 1.5` | `0.125 / 0.375` |
| Dowel | `[138, 138, 4.468608595824945]` | `0.8 / 1.0` per-side depth | `0.15 / 0.3` |

- **Plug, Snap, Dowel:** each half has ordered connector kinds `[0, 2, 1]`;
  the pin is `Connector-3`.
- **Dowel, Snap, Plug:** each half has ordered connector kinds `[1, 2, 0]`;
  the pin is `Connector-1`.

Pinned Native accepts both orders in both official and seeded lanes. Each
produces three objects with volume counts `[4, 4, 1]`, family checksum `3`,
and connector count `3`. The upper connector volumes are all negative. On
the lower half the Dowel clip is negative and the Plug and Snap are model
parts. The pinned lane receipts and isolated streams agree per order. Compare
against each order's own receipt rather than treating the two outputs as
permutations of a single result.

### Existing two-Snap cases

Before changing the tests, the pinned Cut probe ran both existing tilted
rejections with their exact fixture, frame, points, order and parameters.
Each entry has radius and depth `1.5`; the table lists the two XY points in
encounter order (converted to XYZ on the same frame) and each entry's
radius/height tolerances.

| Existing case | Ordered XY points | Tolerances |
|---|---|---|
| `web/e2e/planarCutTiltedMixedPlugSnap.spec.ts`: tilted two-Snap rejection | `[133.75, 138]`, `[137.25, 137.75]` | `0.125 / 0.375` |
| `web/e2e/planarCutTiltedSnap.spec.ts`: frame-scoped two-Snap rejection | `[136.75, 135]`, `[133.75, 138]` | `0.25 / 0.5` |

Native accepts both exact inputs in both lanes. Each produces two halves with
three volumes apiece, checksum `2`, ordered bindings `[2, 2]`, and no detached
pin. Native readback retains both ordered bindings, and each case's isolated
upper/lower streams agree across lanes. Convert both tests in place to
Native-backed positive cases, keeping their exact inputs. Their expected
outcome changes because the old rejection was Ares's family guard, not an
upstream restriction on repeated entries. Do not delete either case or
weaken the neighboring rejection checks.

### Focused verification

- Run the two three-kind witnesses through the public browser API on the
  unchanged implementation first. Each must reach the existing framed Snap
  guard after the Native witness succeeds; verify scene and Save Project bytes
  are unchanged by rejection. The converted two-Snap cases must also fail
  first at the same guard with their exact Native-accepted inputs.
- On the implementation tip, compare ordered live names, volume kinds, mesh
  hashes, transforms and placements to the pinned Native receipts. Compare
  first-save geometry to Native `objects` and reopened/resaved geometry to
  Native `reopened_objects`; assert persisted order, types, ordinals,
  tolerances and family identity. Compare each isolated upper/lower stream
  (and detached pin where present) in both lanes with only the established
  generator/timestamp normalization.
- Keep both accepted tilted Plug/Snap pair orders as positive controls and
  the valid identity-frame mixed Plug/Snap request as a no-mutation rejection.
  Retain the tilted singleton Snap and Plug/Dowel list controls, malformed
  centers, off-plane centers and option-exclusion checks. No expected output
  changes for those controls.

Use the spec-only, failing-tests-only, then code-only sequence. Run focused
verification in both pinned Native lanes; the PR and Merge Queue CI run the
complete suite.
