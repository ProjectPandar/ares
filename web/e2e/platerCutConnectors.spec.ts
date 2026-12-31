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

test("Cut Dovetail mode runs a groove cut", async ({ page }) => {
  test.setTimeout(180_000);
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
  await expect(panel.getByRole("button", { name: "Add connectors", exact: true })).toBeDisabled();
  await panel.getByLabel("Dovetail depth", { exact: true }).fill("1");
  await panel.getByLabel("Dovetail width", { exact: true }).fill("4");
  await panel.getByRole("button", { name: "Perform cut", exact: true }).click();
  await expect(cutPanel(page)).toHaveCount(0);
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBeGreaterThan(0);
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
