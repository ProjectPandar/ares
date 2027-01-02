import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const PLANAR = fileURLToPath(new URL("../../tests/parity/planar-cut/", import.meta.url));
const objectList = (page: Page) => page.getByTestId("object-list");
const cutPanel = (page: Page) => page.locator(".cut-panel");

async function connectorProbe(page: Page) {
  const raw = await page.locator("[data-cut-connectors]").first().getAttribute("data-cut-connectors");
  return raw ? (JSON.parse(raw) as { connectors: Record<string, unknown>[] }).connectors : [];
}

async function openConnectorPanel(page: Page) {
  const name = "cut-prism.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectList(page).locator(".object-row.object-nested").first();
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  const panel = cutPanel(page);
  await expect(panel).toBeVisible();
  await panel.getByRole("button", { name: "Add connectors", exact: true }).click();
  await expect(panel.getByText("Connectors", { exact: true })).toBeVisible();
  const box = (await page.getByTestId("viewport").first().boundingBox())!;
  const grabbers = async () => {
    const raw = await page.locator("[data-cut-grabbers]").first().getAttribute("data-cut-grabbers");
    return raw ? (JSON.parse(raw) as { plane: [number, number]; center: [number, number] }) : null;
  };
  const at = ([x, y]: [number, number]) => [box.x + x, box.y + y] as const;
  return { panel, grabbers, at, box };
}

test("Cut connector panel adds, edits, multi-selects, validates and cuts", async ({ page }) => {
  test.setTimeout(240_000);
  const { panel, grabbers, at } = await openConnectorPanel(page);
  const handles = (await grabbers())!;
  await page.mouse.click(...at(handles.center));
  await expect.poll(async () => (await connectorProbe(page)).length).toBe(1);
  let connectors = await connectorProbe(page);
  expect(connectors[0]).toMatchObject({
    selected: true,
    invalid: false,
    type: "plug",
    style: "prism",
    shape: "circle",
    radius: 1.25,
    height: 3,
  });

  await panel.getByRole("radio", { name: "Snap", exact: true }).check();
  await expect(panel.getByLabel("Shape", { exact: true })).toBeDisabled();
  await panel.getByRole("radio", { name: "Dowel", exact: true }).check();
  await expect(panel.getByLabel("Style", { exact: true })).toBeDisabled();
  await expect(panel.getByLabel("Style", { exact: true })).toHaveValue("prism");
  await panel.getByRole("radio", { name: "Plug", exact: true }).check();
  await panel.getByLabel("Style", { exact: true }).selectOption("frustum");
  await panel.getByLabel("Shape", { exact: true }).selectOption("hexagon");
  await panel.getByLabel("Size", { exact: true }).fill("4");
  await panel.getByLabel("Depth", { exact: true }).fill("1");
  await panel.getByLabel("Size tolerance", { exact: true }).fill("0.4");
  await panel.getByLabel("Depth tolerance", { exact: true }).fill("0.2");
  await panel.getByLabel("Rotation", { exact: true }).fill("30");
  await expect.poll(async () => (await connectorProbe(page))[0]?.shape).toBe("hexagon");
  connectors = await connectorProbe(page);
  expect(connectors[0]).toMatchObject({
    type: "plug",
    style: "frustum",
    shape: "hexagon",
    radius: 2,
    height: 1,
  });
  expect(Number(connectors[0].zAngle)).toBeCloseTo(Math.PI / 6, 5);

  await page.mouse.click(...at([handles.center[0], handles.center[1] + 8]));
  await expect.poll(async () => (await connectorProbe(page)).length).toBe(2);
  connectors = await connectorProbe(page);
  expect(connectors[0].selected).toBe(false);
  expect(connectors[1].selected).toBe(true);
  await panel.getByLabel("Depth", { exact: true }).fill("3");
  await panel.getByLabel("Size", { exact: true }).fill("2.5");
  await expect
    .poll(async () => (await connectorProbe(page)).map((item) => [item.radius, item.height]))
    .toEqual([
      [2, 1],
      [1.25, 3],
    ]);
  const first = at(connectors[0].screen as [number, number]);
  const second = at(connectors[1].screen as [number, number]);
  await page.mouse.click(...first);
  await expect.poll(async () => (await connectorProbe(page)).map((item) => item.selected)).toEqual([true, false]);
  await page.keyboard.down("Shift");
  await page.mouse.click(...second);
  await page.keyboard.up("Shift");
  await expect.poll(async () => (await connectorProbe(page)).map((item) => item.selected)).toEqual([true, true]);
  await expect(panel.getByLabel("Depth", { exact: true })).toHaveValue("");
  await panel.getByLabel("Depth", { exact: true }).fill("2");
  await expect
    .poll(async () => (await connectorProbe(page)).map((item) => [item.radius, item.height]))
    .toEqual([
      [2, 2],
      [1.25, 2],
    ]);
  await panel.getByLabel("Shape", { exact: true }).selectOption("square");
  await expect.poll(async () => (await connectorProbe(page)).map((item) => item.shape)).toEqual(["square", "square"]);

  await page.keyboard.press("ControlOrMeta+a");
  await expect.poll(async () => (await connectorProbe(page)).map((item) => item.selected)).toEqual([true, true]);
  await page.keyboard.press("Delete");
  await expect.poll(async () => (await connectorProbe(page)).length).toBe(0);

  await page.mouse.click(...at(handles.center));
  await expect.poll(async () => (await connectorProbe(page)).length).toBe(1);
  await page.mouse.click(
    handles.center[0] + 4 + (await page.getByTestId("viewport").first().boundingBox())!.x,
    handles.center[1] + (await page.getByTestId("viewport").first().boundingBox())!.y,
  );
  await expect.poll(async () => (await connectorProbe(page)).length).toBe(2);
  await expect(panel.getByText("Invalid connectors detected", { exact: false })).toBeVisible();
  await expect(panel.getByText("Some connectors are overlapped", { exact: false })).toBeVisible();
  await page.keyboard.press("Delete");
  await expect.poll(async () => (await connectorProbe(page)).length).toBe(1);
  await expect(panel.getByText("Invalid connectors detected", { exact: false })).toHaveCount(0);

  await panel.getByRole("button", { name: "Confirm connectors", exact: true }).click();
  await expect(panel.getByRole("button", { name: "Edit connectors", exact: true })).toBeVisible();
  await expect(panel.getByLabel("Keep upper part", { exact: true })).toBeDisabled();
  await expect(panel.getByLabel("Keep upper part", { exact: true })).toBeChecked();
  await expect(panel.getByLabel("Cut to parts", { exact: true })).toBeDisabled();
  await panel.getByRole("button", { name: "Perform cut", exact: true }).click();
  await expect(cutPanel(page)).toHaveCount(0);
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  const probe = await uiProbe(page);
  for (const object of probe.objects) {
    expect(object.volumes.some((volume) => volume.name.startsWith("Connector-"))).toBe(true);
  }
});

async function openDovetail(page: Page) {
  const name = "cut-prism.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectList(page).locator(".object-row.object-nested").first();
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  const panel = cutPanel(page);
  await expect(panel).toBeVisible();
  await panel.getByLabel("Cut mode", { exact: true }).selectOption("groove");
  await expect(panel.getByLabel("Dovetail depth", { exact: true })).toBeVisible();
  return panel;
}

test("Cut Dovetail mode runs a groove cut", async ({ page }) => {
  test.setTimeout(180_000);
  const panel = await openDovetail(page);
  await panel.getByLabel("Dovetail depth", { exact: true }).fill("1");
  await panel.getByLabel("Dovetail width", { exact: true }).fill("4");
  await panel.getByRole("button", { name: "Perform cut", exact: true }).click();
  await expect(cutPanel(page)).toHaveCount(0);
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBeGreaterThan(0);
});

test("Cut Dovetail mode starts from the camera pixel size and resets to it", async ({ page }) => {
  test.setTimeout(180_000);
  const panel = await openDovetail(page);
  const depth = panel.getByLabel("Dovetail depth", { exact: true });
  await expect(depth).not.toHaveValue("1.00");
  const initialDepth = Number(await depth.inputValue());
  const initialWidth = Number(await panel.getByLabel("Dovetail width", { exact: true }).inputValue());
  expect(initialDepth).toBeGreaterThan(1);
  expect(initialWidth).toBeGreaterThanOrEqual(initialDepth);
  expect(initialWidth).toBeLessThanOrEqual(4 * initialDepth + 0.01);
  await depth.fill("2");
  await panel.getByRole("button", { name: "Reset Dovetail depth", exact: true }).click();
  await expect(depth).toHaveValue(initialDepth.toFixed(2));
  const width = panel.getByLabel("Dovetail width", { exact: true });
  await width.fill("1.5");
  await panel.getByRole("button", { name: "Reset Dovetail width", exact: true }).click();
  await expect(width).toHaveValue(initialWidth.toFixed(2));
});

test("Cut Dovetail mode disables Cut to parts and hides Reset", async ({ page }) => {
  test.setTimeout(180_000);
  const panel = await openDovetail(page);
  await expect(panel.getByLabel("Cut to parts", { exact: true })).toBeDisabled();
  await expect(panel.getByRole("button", { name: "Reset", exact: true })).toHaveCount(0);
});

test("Cut Dovetail mode disables Gap for one groove and shows Spacing", async ({ page }) => {
  test.setTimeout(180_000);
  const panel = await openDovetail(page);
  const gap = panel.getByLabel("Dovetail gap", { exact: true });
  await expect(gap).toBeDisabled();
  await expect(panel.getByText("Spacing", { exact: true })).toBeVisible();
  await expect(panel.getByText(/^\d+\.\d{2}mm$/)).toBeVisible();
  await panel.getByLabel("Dovetail count", { exact: true }).fill("2");
  await expect(gap).toBeEnabled();
  expect(Number(await gap.getAttribute("max"))).toBeGreaterThan(1);
  await panel.getByLabel("Dovetail count", { exact: true }).fill("1");
  await expect(gap).toBeDisabled();
});

test("Cut Dovetail mode warns about an invalid groove and disables Perform cut", async ({ page }) => {
  test.setTimeout(180_000);
  const panel = await openDovetail(page);
  await panel.getByLabel("Dovetail flap angle", { exact: true }).fill("120");
  await panel.getByLabel("Dovetail width", { exact: true }).fill("1");
  await expect(panel.getByText("Warning: Cut plane with groove is invalid", { exact: true })).toBeVisible();
  await expect(panel.getByRole("button", { name: "Perform cut", exact: true })).toBeDisabled();
});

test("Connector number fields keep typed digits and show two decimals", async ({ page }) => {
  test.setTimeout(120_000);
  const { panel, grabbers, at } = await openConnectorPanel(page);
  const handles = (await grabbers())!;
  await page.mouse.click(...at(handles.center));
  await expect.poll(async () => (await connectorProbe(page)).length).toBe(1);
  const size = panel.getByLabel("Size", { exact: true });
  await size.focus();
  await page.keyboard.press("ControlOrMeta+a");
  await size.pressSequentially("4.25");
  await expect.poll(async () => (await connectorProbe(page))[0]?.radius).toBeCloseTo(2.125, 5);
  await size.blur();
  await expect(size).toHaveValue("4.25");
});

test("Reset with connectors is one undo step", async ({ page }) => {
  test.setTimeout(240_000);
  const { panel, grabbers, at } = await openConnectorPanel(page);
  const handles = (await grabbers())!;
  await page.mouse.click(...at(handles.center));
  await expect.poll(async () => (await connectorProbe(page)).length).toBe(1);
  await panel.getByRole("button", { name: "Confirm connectors", exact: true }).click();
  await expect(panel.getByRole("button", { name: "Edit connectors", exact: true })).toBeVisible();
  const plane = async () =>
    JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
      center: [number, number, number];
    };
  const initial = await plane();
  const movedZ = initial.center[2] + 1;
  await panel.getByLabel("Cut position", { exact: true }).fill(String(movedZ));
  await expect.poll(async () => (await plane()).center[2]).toBe(movedZ);
  await panel.getByRole("button", { name: "Reset", exact: true }).click();
  await expect.poll(async () => (await plane()).center[2]).toBe(initial.center[2]);
  await expect.poll(async () => (await connectorProbe(page)).length).toBe(0);
  await page.keyboard.press("Control+z");
  await expect.poll(async () => (await connectorProbe(page)).length).toBe(1);
  await expect.poll(async () => (await plane()).center[2]).toBe(movedZ);
});

test("Cut Dovetail fields use degree units, no count unit and state-driven reset arrows", async ({ page }) => {
  test.setTimeout(180_000);
  const panel = await openDovetail(page);
  const field = (label: string) => panel.getByLabel(label, { exact: true }).locator("..");
  await expect(field("Dovetail flap angle").locator(".cut-unit")).toHaveText("°");
  await expect(field("Dovetail groove angle").locator(".cut-unit")).toHaveText("°");
  await expect(field("Dovetail count").locator(".cut-unit")).toHaveCount(0);
  const reset = (label: string) => panel.getByRole("button", { name: `Reset ${label}`, exact: true });
  for (const label of ["depth", "width", "flap angle", "groove angle", "count", "gap"]) {
    await expect(reset(`Dovetail ${label}`)).toBeDisabled();
  }
  const depth = panel.getByLabel("Dovetail depth", { exact: true });
  const depthTolerance = panel.getByLabel("Dovetail depth tolerance", { exact: true });
  const initialDepth = await depth.inputValue();
  await depthTolerance.fill("0.2");
  await expect(reset("Dovetail depth")).toBeEnabled();
  await reset("Dovetail depth").click();
  await expect(depth).toHaveValue(initialDepth);
  await expect(depthTolerance).toHaveValue("0.10");
  await expect(reset("Dovetail depth")).toBeDisabled();
  const width = panel.getByLabel("Dovetail width", { exact: true });
  const widthTolerance = panel.getByLabel("Dovetail width tolerance", { exact: true });
  const initialWidth = await width.inputValue();
  await width.fill("1.5");
  await widthTolerance.fill("0.2");
  await expect(reset("Dovetail width")).toBeEnabled();
  await reset("Dovetail width").click();
  await expect(width).toHaveValue(initialWidth);
  await expect(widthTolerance).toHaveValue("0.10");
  await panel.getByLabel("Dovetail flap angle", { exact: true }).fill("30");
  await expect(reset("Dovetail flap angle")).toBeEnabled();
  await reset("Dovetail flap angle").click();
  await expect(panel.getByLabel("Dovetail flap angle", { exact: true })).toHaveValue("60");
  await expect(reset("Dovetail flap angle")).toBeDisabled();
  await panel.getByLabel("Dovetail groove angle", { exact: true }).fill("5");
  await expect(reset("Dovetail groove angle")).toBeEnabled();
  await reset("Dovetail groove angle").click();
  await expect(panel.getByLabel("Dovetail groove angle", { exact: true })).toHaveValue("0");
  await expect(reset("Dovetail groove angle")).toBeDisabled();
  await panel.getByLabel("Dovetail count", { exact: true }).fill("2");
  await expect(reset("Dovetail count")).toBeEnabled();
  await reset("Dovetail count").click();
  await expect(panel.getByLabel("Dovetail count", { exact: true })).toHaveValue("1");
  await expect(reset("Dovetail count")).toBeDisabled();
  await panel.getByLabel("Dovetail count", { exact: true }).fill("2");
  const gap = panel.getByLabel("Dovetail gap", { exact: true });
  await expect(gap).toBeEnabled();
  await expect(reset("Dovetail gap")).toBeDisabled();
  await gap.fill("5");
  await expect(reset("Dovetail gap")).toBeEnabled();
  await reset("Dovetail gap").click();
  await expect(gap).toHaveValue("10.00");
  await expect(reset("Dovetail gap")).toBeDisabled();
  await panel.getByLabel("Dovetail count", { exact: true }).fill("1");
  await expect(gap).toBeDisabled();
  await expect(reset("Dovetail gap")).toBeDisabled();
});

test("Cut Dovetail keeps Size and Cut position visible and has no Add connectors button", async ({ page }) => {
  test.setTimeout(180_000);
  const panel = await openDovetail(page);
  await expect(panel.getByRole("button", { name: "Add connectors", exact: true })).toHaveCount(0);
  await expect(panel.getByText("Size", { exact: true })).toBeVisible();
  const cutPosition = panel.getByLabel("Cut position", { exact: true });
  await expect(cutPosition).toBeVisible();
  await expect(cutPosition).toBeEnabled();
  const before = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
  };
  const moved = before.center[2] + 1;
  await cutPosition.fill(String(moved));
  await expect
    .poll(async () => {
      const raw = await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane");
      return raw ? (JSON.parse(raw) as { center: [number, number, number] }).center[2] : NaN;
    })
    .toBe(moved);
});

test("Cut Dovetail window keeps the original section layout", async ({ page }) => {
  test.setTimeout(180_000);
  const panel = await openDovetail(page);
  for (const label of [
    "Groove:",
    "Multiple:",
    "Depth",
    "Width",
    "Flap Angle",
    "Groove Angle",
    "Count",
    "Gap",
    "Spacing",
    "After cut:",
  ]) {
    await expect(panel.getByText(label, { exact: true })).toBeVisible();
  }
  await expect(panel.getByLabel("Dovetail depth slider", { exact: true })).toBeVisible();
  await expect(panel.getByLabel("Dovetail gap slider", { exact: true })).toBeVisible();
  await expect(panel.locator(".cut-part-marker.upper")).toBeVisible();
  await expect(panel.locator(".cut-part-marker.lower")).toBeVisible();
  await expect(panel.getByRole("button", { name: "Perform cut", exact: true })).toHaveClass(/primary/);
});

test("Connector window keeps the original heading, rows and accent action", async ({ page }) => {
  test.setTimeout(180_000);
  const { panel } = await openConnectorPanel(page);
  await expect(panel.getByText("Connectors", { exact: true })).toBeVisible();
  await expect(panel.getByRole("button", { name: "Remove connectors", exact: true })).toBeVisible();
  await expect(panel.getByRole("button", { name: "Remove connectors", exact: true })).toBeDisabled();
  await expect(panel.getByRole("button", { name: "Flip cut plane", exact: true })).toBeVisible();
  await expect(panel.getByLabel("Depth slider", { exact: true })).toBeVisible();
  await expect(panel.getByLabel("Size slider", { exact: true })).toBeVisible();
  await expect(panel.getByRole("button", { name: "Confirm connectors", exact: true })).toHaveClass(/primary/);
});

test("Cut Dovetail greys Gap and Spacing while Count is one", async ({ page }) => {
  test.setTimeout(180_000);
  const panel = await openDovetail(page);
  const gapBox = panel.getByLabel("Dovetail gap", { exact: true }).locator("..");
  const spacing = panel.locator(".cut-spacing-row");
  const opacity = (locator: ReturnType<typeof panel.locator>) =>
    locator.evaluate((element) => Number(getComputedStyle(element).opacity));
  await expect(gapBox).toHaveClass(/cut-disabled/);
  await expect(spacing).toHaveClass(/cut-disabled/);
  expect(await opacity(gapBox)).toBeLessThan(0.8);
  expect(await opacity(spacing)).toBeLessThan(0.8);
  await panel.getByLabel("Dovetail count", { exact: true }).fill("2");
  await expect(gapBox).not.toHaveClass(/cut-disabled/);
  await expect(spacing).not.toHaveClass(/cut-disabled/);
  expect(await opacity(gapBox)).toBe(1);
  expect(await opacity(spacing)).toBe(1);
});
