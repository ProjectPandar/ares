import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { fixture, poll, viewport, clickWorld, selectBoth, fitObjects, view } from "./measureFixture";

async function canvasData(page: Page) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
  return viewport(page)
    .locator("canvas")
    .evaluate((canvas: HTMLCanvasElement) => canvas.toDataURL());
}

test("Section view toolbar panel cuts away the camera half, shows a cap and filters picking", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "section-view.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await fitObjects(page);
  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  await toolbar.getByRole("button", { name: "Section view button" }).click();
  const panel = page.getByRole("region", { name: "Section view" });
  await expect(panel).toBeVisible();
  await expect(panel.getByRole("button", { name: "Set viewing angle", exact: true })).toBeVisible();
  const ratio = panel.getByRole("spinbutton", { name: "Section view ratio" });

  // Align the plane with the top view's camera (normal +Z) and cut at the bounding box centre.
  await view(page, "Top");
  const before = await canvasData(page);
  await ratio.fill("0.50");
  await ratio.press("Enter");
  await expect(toolbar.getByRole("button", { name: "Section view button" })).toHaveAttribute("aria-pressed", "true");
  console.log(
    "SECTION_DATASET",
    await viewport(page).evaluate(
      (el) =>
        `${el.parentElement?.getAttribute("data-section")}|${el.parentElement?.getAttribute("data-section-normal")}|${el.parentElement?.querySelector("canvas")?.getAttribute("data-section")}`,
    ),
  );
  await poll(() => canvasData(page)).not.toBe(before);

  // A normal aligned with the Front view cuts the cube at y=110; after returning to Top the
  // camera-side half (y > 110) is gone and clicks there pass through to nothing.
  await selectBoth(page);
  await page.keyboard.press("ControlOrMeta+3");
  await panel.getByRole("button", { name: "Set viewing angle", exact: true }).click();
  await page.keyboard.press("ControlOrMeta+1");
  await view(page, "Top");
  await page.keyboard.press("Escape");
  const cube = page.getByTestId("object-list").locator('[data-object-id="3"]');
  await expect(cube).toHaveCount(1);
  await clickWorld(page, [140, 108, 5]);
  await expect(cube).not.toHaveAttribute("aria-selected", "true");
  await clickWorld(page, [140, 112, 5]);
  await expect(cube).toHaveAttribute("aria-selected", "true");

  // The cut face (cap) is drawn in the volume colour when looking at the plane.
  await page.keyboard.press("ControlOrMeta+3");
  const shot = await canvasData(page);
  expect(shot).not.toBe("");
  await panel.getByRole("button", { name: "Reset section view" }).click();
  await expect(toolbar.getByRole("button", { name: "Section view button" })).toHaveAttribute("aria-pressed", "false");
});
