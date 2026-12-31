import { type Page, expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { dragOutAndRelease } from "./pointerCaptureProbe";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { openPainted } from "./colourPaintingProject";
import {
  fixture,
  poll,
  viewport,
  panel,
  selection,
  rows,
  objects,
  position,
  clickWorld,
  shiftClickWorld,
  screenPoint,
  view,
  openMeasure,
  selectBoth,
  fitObjects,
  CIRCLE_POINT,
  CIRCLE_TOP,
  CENTER_TOP,
  CENTER_BOTTOM,
  D_TOP,
  D_BOTTOM,
  D_CHORD,
  CUBE_TOP,
  CUBE_BOTTOM_EDGE,
  CUBE_SIDE_EDGE,
  CUBE_A,
  CUBE_B,
} from "./measureFixture";

test("Measure selects faces, edges, circles and centres; points, dimensions, units, copy, keys and plates", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await openApp(page);
  await importAppFixture(page, "measure.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await expect(viewport(page).locator("canvas")).toBeVisible();
  await selectBoth(page);
  await fitObjects(page);
  await openMeasure(page);
  await expect(
    page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Measure", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");

  // Two parallel faces: distance, dimension label, Edit-to-scale (one volume) and the reset-first tip.
  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await view(page, "Bottom");
  await clickWorld(page, D_BOTTOM);
  await poll(() => selection(page, 1).textContent()).toBe("Plane");
  await poll(() => rows(page)).toEqual({ Distance: "2.000 mm" });
  await expect(panel(page).locator(".measure-dimension-label")).toContainText("2.000 mm");
  await expect(panel(page).getByRole("button", { name: "Edit to scale" })).toBeVisible();
  await panel(page).getByRole("button", { name: "Reset Selection 1" }).click();
  await poll(() => selection(page, 1).textContent()).toBe("None");
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await poll(() => panel(page).locator(".measure-reset-tip").textContent()).toBe(
    "Feature 1 has been reset, \nfeature 2 has been feature 1",
  );
  await page.keyboard.press("Delete");
  await poll(() => selection(page, 0).textContent()).toBe("None");

  // Circle twice deselects; feature <-> centre switches in place; hole centre to hole centre.
  await view(page, "Top");
  await clickWorld(page, CIRCLE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await clickWorld(page, CIRCLE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await clickWorld(page, CIRCLE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await clickWorld(page, CENTER_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Center of circle");
  await clickWorld(page, CIRCLE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await clickWorld(page, CENTER_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Center of circle");
  await view(page, "Bottom");
  await clickWorld(page, CIRCLE_POINT);
  await poll(() => selection(page, 1).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await clickWorld(page, CENTER_BOTTOM);
  await poll(() => selection(page, 1).textContent()).toBe("Center of circle");
  await poll(() => rows(page)).toEqual({
    "Direct distance": "2.000 mm",
    "Distance XYZ": "X: 0.000, Y: -0.000, Z: -2.000",
  });
  await rowDelete(page);

  // Shift+click picks a point on the hovered feature; the single circle shows its radius and edit label.
  await view(page, "Top");
  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await shiftClickWorld(page, D_TOP);
  await poll(() => selection(page, 1).textContent()).toBe("Point on plane");
  await rowDelete(page);
  await view(page, "Bottom");
  await clickWorld(page, CIRCLE_POINT);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await expect(panel(page).locator(".measure-dimension-label")).toContainText("5.000 mm");
  await rowDelete(page);

  // Two bottom edges: 90 degree angle and 25 mm distance, with angle and distance labels.
  await clickWorld(page, D_CHORD);
  await poll(() => selection(page, 0).textContent()).toBe("Edge (Length: 10.000 mm)");
  await clickWorld(page, CUBE_BOTTOM_EDGE);
  await poll(() => selection(page, 1).textContent()).toBe("Edge (Length: 10.000 mm)");
  await poll(() => rows(page)).toEqual({ Angle: "90.000°", Distance: "25.000 mm" });
  await rowDelete(page);

  // Cube vertices: direct/XYZ rows, read-only X/Y/Z boxes, dimension label, copy and remembered unit.
  await view(page, "Top");
  await clickWorld(page, CUBE_A);
  await poll(() => selection(page, 0).textContent()).toBe("Vertex");
  await clickWorld(page, CUBE_B);
  await poll(() => selection(page, 1).textContent()).toBe("Vertex");
  await expect
    .poll(() => rows(page))
    .toEqual({ "Direct distance": "10.000 mm", "Distance XYZ": "X: 0.000, Y: 10.000, Z: 0.000" });
  await expect(panel(page).getByRole("spinbutton", { name: "Distance X" })).toBeDisabled();
  await expect(panel(page).getByRole("spinbutton", { name: "Distance Y" })).toHaveValue("10.00");
  await expect(panel(page).getByRole("spinbutton", { name: "Distance Z" })).toBeDisabled();
  await panel(page)
    .getByRole("group", { name: "Units", exact: true })
    .getByRole("button", { name: "in", exact: true })
    .click();
  await poll(() => rows(page)).toEqual({
    "Direct distance": "0.394 in",
    "Distance XYZ": "X: 0.000, Y: 0.394, Z: 0.000",
  });
  await panel(page).getByRole("button", { name: "Copy Direct distance", exact: true }).click();
  await poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe("Direct distance: 0.394 in");
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);

  // Reopening remembers inches and keeps the selected volumes; shortcuts are listed.
  await openMeasure(page);
  await expect(
    panel(page).getByRole("group", { name: "Units" }).getByRole("button", { name: "in", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");
  await panel(page).locator("summary").click();
  await expect(panel(page).locator(".measure-shortcuts")).toContainText("Select point");
  await expect(panel(page).locator(".measure-shortcuts")).toContainText("Restart selection");
  await expect(panel(page).locator(".measure-shortcuts")).toContainText("Cancel a feature until exit");
  await panel(page)
    .getByRole("group", { name: "Units", exact: true })
    .getByRole("button", { name: "mm", exact: true })
    .click();
  await rowDelete(page);

  // Cross-object parallel faces, plate switch keeps the window and measurement, Done closes.
  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await clickWorld(page, CUBE_TOP);
  await poll(() => selection(page, 1).textContent()).toBe("Plane");
  await poll(() => rows(page)).toEqual({ Distance: "8.000 mm" });
  await page
    .getByTestId("object-list")
    .getByRole("treeitem", { name: /^Plate 2\b/u })
    .locator(".object-name")
    .click();
  await expect.poll(async () => (await viewport(page).getAttribute("data-plates"))?.includes('"current":1')).toBe(true);
  await expect(panel(page)).toBeVisible();
  await poll(() => rows(page)).toEqual({ Distance: "8.000 mm" });
  await page
    .getByTestId("object-list")
    .getByRole("treeitem", { name: /^Plate 1\b/u })
    .locator(".object-name")
    .click();
  await expect.poll(async () => (await viewport(page).getAttribute("data-plates"))?.includes('"current":0')).toBe(true);
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  await page.keyboard.press("u");
  await expect(panel(page)).toBeVisible();
  await page.keyboard.press("u");
  await expect(panel(page)).toHaveCount(0);
});

// The pointer meets a cylinder of 5 screen pixels round the edge (GLGizmoMeasure.cpp:801-806, 1270-1273).
test("Measure picks the edge point under the pointer when zoomed in", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "measure.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await selectBoth(page);
  await fitObjects(page, "Current plate");
  await openMeasure(page);
  await page.mouse.move(...(await screenPoint(page, CUBE_SIDE_EDGE)));
  await poll(() => panel(page).getAttribute("data-measure-hover")).toContain("Edge");
  await page.keyboard.down("Shift");
  await poll(() => panel(page).getAttribute("data-measure-point")).not.toBe("");
  const [x, y, z] = (await panel(page).getAttribute("data-measure-point"))!.split(",").map(Number);
  await page.keyboard.up("Shift");
  expect([x, z]).toEqual([135, 10]);
  expect(Math.abs(y - 110)).toBeLessThan(0.3);
});

async function rowDelete(page: Page) {
  await page.keyboard.press("Delete");
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await poll(() => selection(page, 1).textContent()).toBe("None");
}

test("Measure resets on undo, position move and list delete; measures selected volumes only; edits to scale once", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await openApp(page);
  await importAppFixture(page, "measure.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await expect(objects(page)).toHaveCount(2);
  await objects(page).nth(0).click();
  await fitObjects(page);

  // The cube is not selected, so it is hidden and cannot be measured; a click beside the model
  // neither closes the tool nor changes the selection.
  await openMeasure(page);
  await clickWorld(page, CUBE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await expect(panel(page)).toBeVisible();
  await expect(objects(page).nth(0)).toHaveAttribute("aria-selected", "true");

  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await view(page, "Bottom");
  await clickWorld(page, D_BOTTOM);
  await poll(() => selection(page, 1).textContent()).toBe("Plane");
  await poll(() => rows(page)).toEqual({ Distance: "2.000 mm" });

  // Move via the Position field: picks clear, the next pick is the new position.
  await expect(position(page, "X")).toHaveValue("112.50");
  await position(page, "X").fill("122.50");
  await position(page, "X").press("Enter");
  await expect(position(page, "X")).toHaveValue("122.50");
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await poll(() => selection(page, 1).textContent()).toBe("None");
  await view(page, "Top");
  await clickWorld(page, [122, 110, 2]);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");

  // Ctrl+Z restores the model and clears the picks; the old position picks again.
  await page.keyboard.press("ControlOrMeta+z");
  await expect(position(page, "X")).toHaveValue("112.50");
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await poll(() => selection(page, 1).textContent()).toBe("None");
  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");

  // Delete the measured object from the list: the window stays with both selections empty; the
  // remaining object can be selected and measured.
  await objects(page).nth(0).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect(objects(page)).toHaveCount(1);
  await expect(panel(page)).toBeVisible();
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await poll(() => selection(page, 1).textContent()).toBe("None");
  await objects(page).nth(0).click();
  await clickWorld(page, CUBE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");

  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);

  // Edit to scale on a single circle: Cancel, Scale all and Enter; one undo step reverts the scale.
  await openApp(page);
  await importAppFixture(page, "measure-scale.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await expect(objects(page)).toHaveCount(2);
  await objects(page).nth(0).click();
  await fitObjects(page);
  await view(page, "Bottom");
  await openMeasure(page);
  await clickWorld(page, CIRCLE_POINT);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await panel(page).getByRole("button", { name: "Edit to scale" }).click();
  const dialog = panel(page).getByRole("dialog", { name: "Edit to scale" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("spinbutton")).toHaveValue("5.000");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await panel(page).getByRole("button", { name: "Edit to scale" }).click();
  await dialog.getByRole("spinbutton").fill("10");
  await dialog.getByRole("button", { name: "Scale all" }).click();
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 20.000 mm)");
  await expect(panel(page).locator(".measure-dimension-label")).toContainText("10.000 mm");
  await page.keyboard.press("ControlOrMeta+z");
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await clickWorld(page, CIRCLE_POINT);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await panel(page).getByRole("button", { name: "Edit to scale" }).click();
  await dialog.getByRole("spinbutton").fill("10");
  await dialog.getByRole("spinbutton").press("Enter");
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 20.000 mm)");
});

test("Measure closes the painting and Brim Ears tools and they close Measure", async ({ page }) => {
  test.setTimeout(240_000);
  await openPainted(page);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  const toolbar = page.getByRole("toolbar", { name: "Gizmos" });
  const button = (name: string) => toolbar.getByRole("button", { name, exact: true });
  const color = page.getByRole("region", { name: "Color Painting", exact: true });
  const measure = page.getByRole("region", { name: "Measure", exact: true });
  const brim = page.getByRole("region", { name: "Brim Ears", exact: true });
  await expect(button("Measure")).toBeEnabled();
  await expect(button("Brim Ears")).toBeEnabled();

  await button("Color Painting").click();
  await expect(color).toBeVisible();
  await button("Measure").click();
  await expect(measure).toBeVisible();
  await expect(color).toHaveCount(0);
  await expect(button("Color Painting")).toHaveAttribute("aria-pressed", "false");

  await button("Color Painting").click();
  await expect(color).toBeVisible();
  await expect(measure).toHaveCount(0);
  await expect(button("Measure")).toHaveAttribute("aria-pressed", "false");

  await button("Brim Ears").click();
  await expect(brim).toBeVisible();
  await expect(color).toHaveCount(0);
  await button("Measure").click();
  await expect(measure).toBeVisible();
  await expect(brim).toHaveCount(0);
  await button("Brim Ears").click();
  await expect(brim).toBeVisible();
  await expect(measure).toHaveCount(0);
});

test("Measure captures the pointer until release outside the 3D view", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "measure.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await expect(viewport(page).locator("canvas")).toBeVisible();
  await selectBoth(page);
  await fitObjects(page);
  await openMeasure(page);
  await dragOutAndRelease(page, viewport(page).locator("canvas"), { x: 40, y: 40 }, 2);
});
