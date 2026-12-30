import { expect, test } from "bun:test";
import { simplifyNoticeObjects } from "../app/src/state/simplifyNotices.ts";

test("simplify suggestions use the core flag, not triangle or index counts", () => {
  const scene = {
    objects: [
      { id: 7, name: "flagged", simplifySuggestion: true, volumes: [{ id: 3, indexCount: 3 }] },
      { id: 8, name: "large-indices", simplifySuggestion: false, volumes: [{ id: 4, indexCount: 9_000_000 }] },
      { id: 9, name: "missing-flag", volumes: [{ id: 5, indexCount: 12_000_000 }] },
    ],
  };
  expect(simplifyNoticeObjects(scene)).toEqual([{ id: 7, name: "flagged", volumeId: 3 }]);
});
