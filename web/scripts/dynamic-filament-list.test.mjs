import assert from "node:assert/strict";
import { test } from "node:test";
import {
  FILAMENT_FEATURE_KEYS,
  FILAMENT_PHYSICAL_KEYS,
  filamentChoices,
  filamentOptionEditable,
  filamentOptionVisible,
  normalizeFilamentSelector,
  reconcileFilamentSelectors,
  remapFilamentSelectorAfterRemoval,
  selectedFilamentChoice,
} from "../app/src/sidebar/dynamicFilamentList.ts";

const slots = [
  { slot: 1, type: "PLA", mixed: false },
  { slot: 2, type: "PETG", mixed: false },
  { slot: 3, type: "PLA", mixed: true },
];

const SUPPORT_KEYS = ["support_filament", "support_interface_filament"];
const COPIED_OTHER_KEYS = [
  "wipe_tower_filament",
  "outer_wall_filament_id",
  "inner_wall_filament_id",
  "sparse_infill_filament_id",
];
const UNCOPIED_FEATURE_KEYS = ["internal_solid_filament_id", "top_surface_filament_id", "bottom_surface_filament_id"];
const PHYSICAL_KEYS = ["support_filament", "support_interface_filament", "wipe_tower_filament"];

test("the nine selectors split into physical-only and full lists", () => {
  assert.deepEqual([...FILAMENT_PHYSICAL_KEYS], PHYSICAL_KEYS);
  assert.deepEqual(
    [...FILAMENT_FEATURE_KEYS],
    [
      "outer_wall_filament_id",
      "inner_wall_filament_id",
      "sparse_infill_filament_id",
      "internal_solid_filament_id",
      "top_surface_filament_id",
      "bottom_surface_filament_id",
    ],
  );
  assert.deepEqual(
    filamentChoices(slots, false).map(({ slot, type }) => [slot, type]),
    [
      [0, ""],
      [1, "PLA"],
      [2, "PETG"],
    ],
  );
  assert.deepEqual(
    filamentChoices(slots, true).map(({ slot }) => slot),
    [0, 1, 2, 3],
  );
});

test("a vanished or mixed slot selects Default and maps back to its slot number", () => {
  const physical = filamentChoices(slots, false);
  assert.equal(selectedFilamentChoice(physical, 0).slot, 0);
  assert.equal(selectedFilamentChoice(physical, 2).slot, 2);
  assert.equal(selectedFilamentChoice(physical, 3).slot, 0);
  assert.equal(selectedFilamentChoice(filamentChoices(slots, true), 3).slot, 3);
});

test("deletion table: v <= n stays, including the deleted slot and later slots", () => {
  // Old 3 filaments, delete slot 2: n = 2.
  const after = [false, false];
  for (const key of [...PHYSICAL_KEYS, ...FILAMENT_FEATURE_KEYS]) {
    for (const v of [0, 1, 2]) {
      assert.equal(remapFilamentSelectorAfterRemoval(key, v, 2, 2, after), v, `${key} v=${v}`);
    }
  }
  // Delete slot 1: a value on the later slot 2 is still <= n=2 and stays.
  for (const key of [...PHYSICAL_KEYS, ...FILAMENT_FEATURE_KEYS]) {
    assert.equal(remapFilamentSelectorAfterRemoval(key, 2, 1, 2, after), 2, `${key} later slot`);
  }
});

test("deletion table: v > n only rewrites support keys, keeps copied keys and zeroes uncopied keys", () => {
  // Old 3 filaments, n = 2. v=3 (the last slot).
  for (const key of SUPPORT_KEYS) {
    for (const removed of [1, 2, 3]) {
      // Deleting the last slot itself -> 0; deleting another slot -> v - 1.
      assert.equal(remapFilamentSelectorAfterRemoval(key, 3, removed, 2, [false, false]), removed === 3 ? 0 : 2);
    }
  }
  for (const key of COPIED_OTHER_KEYS) {
    // In p->config but not renumbered: v stays, even when > n; the list shows Default.
    for (const removed of [1, 2, 3]) {
      assert.equal(remapFilamentSelectorAfterRemoval(key, 3, removed, 2, [false, false]), 3);
    }
  }
  for (const key of UNCOPIED_FEATURE_KEYS) {
    // Not in p->config: reset_invalid_filament falls back to 0.
    for (const removed of [1, 2, 3]) {
      assert.equal(remapFilamentSelectorAfterRemoval(key, 3, removed, 2, [false, false]), 0);
    }
  }
});

test("deletion table: a physical key on a mixed slot becomes 0; feature keys keep mixed", () => {
  // Old [physical1, mixed2], delete slot 1 -> n = 1, new slot 1 is mixed.
  const after = [true];
  for (const key of PHYSICAL_KEYS) {
    assert.equal(remapFilamentSelectorAfterRemoval(key, 1, 1, 1, after), 0, key);
  }
  for (const key of FILAMENT_FEATURE_KEYS) {
    assert.equal(remapFilamentSelectorAfterRemoval(key, 1, 1, 1, after), 1, key);
  }
});

test("no deletion: values above the count stay except the three uncopied keys; physical mixed resets", () => {
  const mixed = [false, true];
  // n = 2; v = 4 (> n).
  for (const key of SUPPORT_KEYS) {
    assert.equal(normalizeFilamentSelector(key, 4, 2, mixed), 4, key);
  }
  for (const key of COPIED_OTHER_KEYS) {
    assert.equal(normalizeFilamentSelector(key, 4, 2, mixed), 4, key);
  }
  for (const key of UNCOPIED_FEATURE_KEYS) {
    assert.equal(normalizeFilamentSelector(key, 4, 2, mixed), 0, key);
  }
  // v = 2 (<= n) on a mixed slot.
  for (const key of PHYSICAL_KEYS) {
    assert.equal(normalizeFilamentSelector(key, 2, 2, mixed), 0, key);
  }
  for (const key of FILAMENT_FEATURE_KEYS) {
    assert.equal(normalizeFilamentSelector(key, 2, 2, mixed), 2, key);
  }
  assert.equal(normalizeFilamentSelector("support_filament", 1, 2, mixed), 1);
});

test("interface-only checkbox visibility follows interface != 0 and base == 0", () => {
  const values = (support, interfaceValue) => ({
    support_filament: support,
    support_interface_filament: interfaceValue,
  });
  assert.equal(filamentOptionVisible("support_interface_not_for_body", values(0, 0)), false);
  assert.equal(filamentOptionVisible("support_interface_not_for_body", values(0, 2)), true);
  assert.equal(filamentOptionVisible("support_interface_not_for_body", values(2, 0)), false);
  assert.equal(filamentOptionVisible("support_interface_not_for_body", values(2, 2)), false);
  assert.equal(filamentOptionVisible("support_filament", values(2, 2)), true);
});

test("support selectors depend on support/raft, interface layers and skirt", () => {
  const editable = (values) => ({
    support_filament: filamentOptionEditable("support_filament", values),
    support_interface_filament: filamentOptionEditable("support_interface_filament", values),
  });
  assert.deepEqual(editable({}), { support_filament: false, support_interface_filament: false });
  assert.deepEqual(
    editable({ enable_support: true, support_interface_top_layers: 0, support_interface_bottom_layers: 0 }),
    { support_filament: true, support_interface_filament: false },
  );
  assert.deepEqual(
    editable({ enable_support: true, support_interface_top_layers: 2, support_interface_bottom_layers: 0 }),
    { support_filament: true, support_interface_filament: true },
  );
  assert.deepEqual(editable({ raft_layers: 3, support_interface_bottom_layers: 1 }), {
    support_filament: true,
    support_interface_filament: true,
  });
  assert.deepEqual(editable({ skirt_loops: 2 }), {
    support_filament: true,
    support_interface_filament: false,
  });
});

test("override reconciliation uses the chosen preset base and the deletion table", () => {
  const base = {
    support_filament: "0",
    support_interface_filament: "0",
    wipe_tower_filament: "0",
    outer_wall_filament_id: "0",
    internal_solid_filament_id: "0",
  };
  // Preset base 0, delete filament 1 of 2: values stay Default, nothing becomes modified.
  const preset = reconcileFilamentSelectors({
    overrides: {},
    baseValues: base,
    slots: [{ isMixed: false }],
    removedSlot: 1,
  });
  assert.equal(preset.changed, false);
  assert.deepEqual(preset.overrides, {});

  const removed = reconcileFilamentSelectors({
    overrides: {
      support_filament: 1,
      support_interface_filament: 3,
      wipe_tower_filament: 3,
      outer_wall_filament_id: 3,
      internal_solid_filament_id: 3,
    },
    baseValues: base,
    slots: [{ isMixed: false }, { isMixed: false }],
    removedSlot: 2,
  });
  assert.equal(removed.changed, true);
  assert.deepEqual(removed.overrides, {
    support_filament: 1,
    support_interface_filament: 2,
    wipe_tower_filament: 3,
    outer_wall_filament_id: 3,
  });
});
