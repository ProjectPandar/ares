import { describe, expect, test } from "bun:test";
import { handlePlaterEdit } from "../packages/ares-wasm-js/src/platerEdit.ts";
import {
  activatePlateViewer,
  dropPlateViewers,
  handleViewer,
  keepPlateViewer,
  replaceViewer,
} from "../packages/ares-wasm-js/src/workerViewer.ts";

/**
 * Failure inventory for plate preview retention during plate selection:
 * 1. `handlePlaterEdit({ op: "selectPlate" })` invokes `dropPlateViewers(sessionId)`, freeing all
 *    cached `VertexBuffers` immediately after `plates.ts` calls `plater.preview(index + 1)`.
 * 2. Subsequent `viewRange` / `viewColors` / `movesSlider` / `movesHigher` queries throw
 *    `No toolpaths: slice a project first` and switching back to the other plate returns `false`.
 */
describe("plate preview retention across selectPlate", () => {
  test("selectPlate preserves cached plate viewers and the active preview", () => {
    const freed = [];
    const makeViewer = (name, range) => ({
      name,
      free() {
        freed.push(name);
      },
      viewRange() {
        return new Uint32Array(range);
      },
    });
    const fakeSession = {
      selected: 0,
      selectPlate(index) {
        this.selected = index;
      },
      layout() {
        return JSON.stringify({ objects: [], plates: [] });
      },
    };
    const sessions = new Map([[11, fakeSession]]);
    try {
      // Slice plate 1 and plate 2, caching both plate viewers.
      replaceViewer(makeViewer("plate1", [0, 100]));
      keepPlateViewer(11, 1);
      replaceViewer(makeViewer("plate2", [0, 200]));
      keepPlateViewer(11, 2);

      // Exact sequence from web/app/src/state/plates.ts:18-21: preview(1) then selectPlate(0).
      expect(activatePlateViewer(11, 1)).toBe(true);
      handlePlaterEdit(
        { id: 1, kind: "platerEdit", sessionId: 11, edit: { op: "selectPlate", index: 0 } },
        sessions,
        () => ({}),
      );
      expect(fakeSession.selected).toBe(0);
      expect(freed).toEqual([]);

      const [range] = handleViewer({
        id: 2,
        kind: "viewRange",
        layers: [0, 10],
        visibleRoles: 0xffffffff,
        visibleOptions: 0xffffffff,
      });
      expect(range).toEqual([0, 100]);

      // Switching back to plate 2 still hits the cached viewer.
      expect(activatePlateViewer(11, 2)).toBe(true);
      const [range2] = handleViewer({
        id: 3,
        kind: "viewRange",
        layers: [0, 20],
        visibleRoles: 0xffffffff,
        visibleOptions: 0xffffffff,
      });
      expect(range2).toEqual([0, 200]);
    } finally {
      dropPlateViewers(11);
    }
  });
});
