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

test("the nine selectors split into physical-only and full lists", () => {
  assert.deepEqual(
    [...FILAMENT_PHYSICAL_KEYS],
    ["support_filament", "support_interface_filament", "wipe_tower_filament"],
  );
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
  // Index of an omitted mixed slot is 0 in DynamicFilamentList::index_of.
  assert.equal(selectedFilamentChoice(physical, 3).slot, 0);
  assert.equal(selectedFilamentChoice(filamentChoices(slots, true), 3).slot, 3);
});

test("invalid selector values reset to the project value or zero; mixed physical slots reset to zero", () => {
  const mixed = [false, false, true];
  assert.equal(normalizeFilamentSelector("support_filament", 4, 3, mixed, 1), 1);
  assert.equal(normalizeFilamentSelector("support_filament", 4, 3, mixed, undefined), 0);
  assert.equal(normalizeFilamentSelector("wipe_tower_filament", 3, 3, mixed, 2), 0);
  assert.equal(normalizeFilamentSelector("outer_wall_filament_id", 3, 3, mixed, 0), 3);
  assert.equal(normalizeFilamentSelector("outer_wall_filament_id", 5, 3, mixed, 2), 2);
  assert.equal(normalizeFilamentSelector("outer_wall_filament_id", 0, 3, mixed, 2), 0);
});

test("deleting a filament renumbers the support keys but not wipe-tower or feature keys", () => {
  const after = [false, true]; // physical slot 1, mixed slot 2 after deleting physical slot 2
  assert.equal(remapFilamentSelectorAfterRemoval("support_filament", 2, 2, 2, after, 0), 0);
  assert.equal(remapFilamentSelectorAfterRemoval("support_filament", 3, 2, 2, [false, false], 0), 2);
  assert.equal(remapFilamentSelectorAfterRemoval("support_interface_filament", 1, 2, 2, after, 0), 1);
  assert.equal(remapFilamentSelectorAfterRemoval("wipe_tower_filament", 2, 2, 2, after, 1), 0);
  assert.equal(remapFilamentSelectorAfterRemoval("outer_wall_filament_id", 3, 1, 2, [false, false], 0), 0);
  assert.equal(remapFilamentSelectorAfterRemoval("outer_wall_filament_id", 2, 2, 2, after, 0), 2);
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

test("override reconciliation applies removal renumbering, project fallback and mixed resets", () => {
  const base = {
    support_filament: "0",
    support_interface_filament: "0",
    wipe_tower_filament: "0",
    outer_wall_filament_id: "0",
  };
  const removed = reconcileFilamentSelectors({
    overrides: {
      support_filament: 2,
      support_interface_filament: 3,
      wipe_tower_filament: 3,
      outer_wall_filament_id: 3,
    },
    baseValues: base,
    projectValues: base,
    slots: [{ isMixed: false }, { isMixed: false }],
    removedSlot: 2,
  });
  assert.equal(removed.changed, true);
  assert.deepEqual(removed.overrides, { support_interface_filament: 2 });

  const mixed = reconcileFilamentSelectors({
    overrides: { support_filament: 2, outer_wall_filament_id: 2 },
    baseValues: base,
    projectValues: base,
    slots: [{ isMixed: false }, { isMixed: true }],
  });
  assert.equal(mixed.changed, true);
  assert.deepEqual(mixed.overrides, { outer_wall_filament_id: 2 });
});
