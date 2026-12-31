import { describe, expect, test } from "bun:test";
import { allPlatesState } from "../app/src/state/allPlatesState.ts";

const done = (vertexCount = 1) => ({
  gcodeCheckResult: { errorCode: 0, filamentPrintableConflict: [] },
  toolpaths: vertexCount > 0 ? { vertexCount } : null,
});
const plates = [{ instances: [1] }, { instances: [2] }];

describe("Statistics of All Plates item state", () => {
  test("item exists only with more than one non-empty plate", () => {
    expect(allPlatesState({ plates, plateSlices: {}, plateErrors: {}, selected: false, slicing: false }).showItem).toBe(
      true,
    );
    expect(
      allPlatesState({
        plates: [{ instances: [1] }, { instances: [] }],
        plateSlices: {},
        plateErrors: {},
        selected: false,
        slicing: false,
      }).showItem,
    ).toBe(false);
  });

  test("one filled plate has no item, selection or table even with a stale selected flag", () => {
    const single = allPlatesState({
      plates: [{ instances: [1] }, { instances: [] }],
      plateSlices: { 0: done() },
      plateErrors: {},
      selected: true,
      slicing: false,
    });
    expect(single).toMatchObject({ showItem: false, selected: false, showTable: false });
  });

  test("table shows only when selected, every non-empty plate is sliced and every result has moves", () => {
    const partial = allPlatesState({
      plates,
      plateSlices: { 0: done() },
      plateErrors: {},
      selected: true,
      slicing: false,
    });
    expect(partial).toMatchObject({ state: "slicing", slicedCount: 1, total: 2, showTable: false });
    const unsliced = allPlatesState({
      plates,
      plateSlices: {},
      plateErrors: {},
      selected: true,
      slicing: false,
    });
    expect(unsliced).toMatchObject({ state: "unsliced", slicedCount: 0, showTable: false });
    const full = allPlatesState({
      plates,
      plateSlices: { 0: done(), 1: done() },
      plateErrors: {},
      selected: true,
      slicing: false,
    });
    expect(full).toMatchObject({ state: "sliced", slicedCount: 2, showTable: true, selected: true });
    const noMoves = allPlatesState({
      plates,
      plateSlices: { 0: done(), 1: done(0) },
      plateErrors: {},
      selected: true,
      slicing: false,
    });
    expect(noMoves).toMatchObject({ state: "sliced", validMoves: false, showTable: false });
    const reslicing = allPlatesState({
      plates,
      plateSlices: { 0: done(), 1: done() },
      plateErrors: {},
      selected: true,
      slicing: true,
    });
    expect(reslicing.showTable).toBe(false);
  });

  test("a failed plate deselects the item and hides the table", () => {
    const failed = allPlatesState({
      plates,
      plateSlices: { 0: done(), 1: done() },
      plateErrors: { 1: { status: "error", error: "failed", warnings: [] } },
      selected: true,
      slicing: false,
    });
    expect(failed).toMatchObject({ state: "failed", selected: false, showTable: false });
  });
});
