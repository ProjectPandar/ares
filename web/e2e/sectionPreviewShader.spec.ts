import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { renderSegmentProbe, segmentFragmentShader } from "./segmentShaderProbe";

function segmentProbe() {
  return {
    fragment: segmentFragmentShader(),
    color: [0.2, 0, 0] as [number, number, number],
    colorDirect: [0, 0, 0] as [number, number, number],
    cutColorDirect: [0.4, 0, 0] as [number, number, number],
    world: [0.5, 0, 0] as [number, number, number],
    normal: [0, 0, 1] as [number, number, number],
    alpha: 1,
    segmentId: 0,
    gloss: 0,
    lightTopDir: [0, 0, 1] as [number, number, number],
    orthographic: true,
    positions: [0, 0, 0, 0, 1, 0, 0, 0],
    heightsWidths: [0.2, 0.4, 0, 0, 0.2, 0.4, 0, 0],
  };
}

test("an active section plane discards a behind-plane fragment outside the cut", async ({ page }) => {
  const base = segmentProbe();
  const inactive = await renderSegmentProbe(page, {
    ...base,
    clippingPlane: [0, 0, 0, 1],
  });
  const behind = await renderSegmentProbe(page, {
    ...base,
    clippingPlane: [1, 0, 0, -1],
  });
  expect(inactive[0], "the inactive plane leaves the segment colour alone").toBeGreaterThan(20);
  expect(behind, "the plane cuts away the fragment behind it").toEqual([0, 0, 0, 0]);
});

test("an active section plane draws the cut face inside the extrusion", async ({ page }) => {
  const base = segmentProbe();
  const cut = await renderSegmentProbe(page, {
    ...base,
    world: [0.5, 0, 0.1],
    clippingPlane: [0, 0, -1, 0],
  });
  expect(cut[3], "the cut face is opaque").toBe(255);
  expect(cut[0], "the cut face uses cut_color_direct, not the plain colour").toBeGreaterThan(100);
});
