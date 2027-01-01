import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { setView } from "./groupTransformPointer";
import { viewport } from "./groupTransformSupport";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { observeDrawings, settle, toolpathColourNear, waitForFrame, type Rgb } from "./previewFrame";
import { renderSegmentProbe, segmentFragmentShader } from "./segmentShaderProbe";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const fixture = (name: string) =>
  readFileSync(fileURLToPath(new URL(`../../tests/parity/plater-shading/${name}`, import.meta.url)));

/** `Shaders.hpp:19-26,81-86,231-233,451-452` and `GLCanvas3D.cpp:10093-10098`: plain Preview tone. */
function plainPreviewColour(base: Rgb): Rgb {
  const lightTop = [-0.4574957, 0.4574957, 0.7624929];
  const lightFront = [0.6985074, 0.1397015, 0.6985074];
  const normal = [0, 0, 1];
  const dot = (a: number[], b: number[]) => a.reduce((sum, value, index) => sum + value * b[index], 0);
  const diffuse = 0.6 * 0.8 * Math.max(dot(normal, lightTop), 0) + 0.6 * 0.2 * Math.max(dot(normal, lightFront), 0);
  const reflected = [-lightTop[0], -lightTop[1], -lightTop[2]];
  const specular = 0.6 * 0.25 * Math.pow(Math.max(reflected[2], 0), 20);
  const lit = 0.2 + 0.15 + diffuse + specular;
  const linear = base.map((value) => (value / 255) * lit);
  const luma = 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
  return linear.map((value) => Math.round(Math.max(0, Math.min(1, luma + (value - luma) * 1.15)) * 255)) as Rgb;
}

test("plain Preview uses the 2.5.5 lighting, specular and saturation formula", async ({ page }) => {
  test.setTimeout(240_000);
  await openApp(page);
  await observeDrawings(page);
  await importAppFixture(page, "shapes.3mf", fixture("shapes.3mf"));
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 180_000,
  });
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  const preview = page.getByRole("link", { name: "Preview", exact: true });
  if (await preview.isVisible()) await preview.click();
  await expect(viewport(page)).toHaveAttribute("data-segment-sizes", /^\d+:/, { timeout: 120_000 });
  await settle(page);
  await waitForFrame(page, () => setView(page, "Top"));
  // Cube top layer at X 75, Y 128, Z 29.9: outer/top wall colour (240,64,64), normal +Z.
  const expected = plainPreviewColour([240, 64, 64]);
  await expect
    .poll(
      async () => {
        const got = await toolpathColourNear(page, [75, 128, 29.9]);
        return Math.max(...got.map((value, index) => Math.abs(value - expected[index])));
      },
      { message: `plain Preview top line expected ${expected}`, timeout: 30_000 },
    )
    .toBeLessThanOrEqual(2);
});

test("the highlight uses the orthographic view vector", async ({ page }) => {
  const probe = {
    fragment: segmentFragmentShader(),
    color: [0, 0, 0] as [number, number, number],
    colorDirect: [0, 0, 0] as [number, number, number],
    world: [0, 0, 1] as [number, number, number],
    normal: [0, 0, 1] as [number, number, number],
    alpha: 1,
    segmentId: 0,
    gloss: 0.6,
    lightTopDir: [0, 0, 1] as [number, number, number],
    positions: [0, 0, 0, 0, 1, 0, 0, 0],
    heightsWidths: [0.2, 0.4, 0, 0, 0.2, 0.4, 0, 0],
  };
  const perspective = await renderSegmentProbe(page, {
    ...probe,
    orthographic: false,
  });
  const orthographic = await renderSegmentProbe(page, {
    ...probe,
    orthographic: true,
  });
  expect(perspective[0], "perspective has no highlight for this view vector").toBeLessThan(10);
  expect(orthographic[0], "orthographic sees the highlight").toBeGreaterThan(140);
});

test("glossy segments cut off past a joint plane", async ({ page }) => {
  const probe = {
    fragment: segmentFragmentShader(),
    color: [0.2, 0, 0] as [number, number, number],
    colorDirect: [0, 0, 0] as [number, number, number],
    normal: [0, 0, 1] as [number, number, number],
    alpha: 1,
    segmentId: 0,
    gloss: 0.6,
    lightTopDir: [0, 0, 1] as [number, number, number],
    positions: [0, 0, 0, 0, 1, 0, 0, 0.5, 2, 0, 0, 0],
    heightsWidths: [0.2, 0.4, 0, 0, 0.2, 0.4, 0, 0, 0.2, 0.4, 0, 0],
  };
  const beforeJoint = await renderSegmentProbe(page, {
    ...probe,
    world: [0.5, 0, 0],
    orthographic: false,
  });
  const pastJoint = await renderSegmentProbe(page, {
    ...probe,
    world: [1.5, 0, 0],
    orthographic: false,
  });
  expect(beforeJoint[0], "the segment is drawn at its own side of the joint").toBeGreaterThan(40);
  expect(beforeJoint[3]).toBe(255);
  expect(pastJoint, "the segment is discarded past the joint plane").toEqual([0, 0, 0, 0]);
});
